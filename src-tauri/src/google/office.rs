//! Textvorschau für Office-Dateien (DOCX, XLSX, PPTX) direkt aus der Datei.
//!
//! Die Dateien sind ZIP-Archive mit XML-Inhalten. Für die Vorschau werden nur
//! die Textteile gelesen; es werden keine externen Dienste aufgerufen und
//! keine Dateien verändert oder hochgeladen.

use flate2::read::DeflateDecoder;
use std::collections::HashMap;
use std::io::Read;

const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 200_000;

struct ZipEntry {
    method: u16,
    compressed_size: usize,
    local_offset: usize,
}

#[derive(Debug, Clone)]
struct Attr {
    name: String,
    value: String,
}

#[derive(Debug, Clone)]
enum Event {
    Start {
        name: String,
        attrs: Vec<Attr>,
        self_closing: bool,
    },
    End {
        name: String,
    },
    Text(String),
}

/// Liefert eine Textvorschau für die unterstützten Office-Formate.
pub fn extract(mime: &str, bytes: &[u8]) -> Option<String> {
    let text = match mime {
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => {
            extract_docx(bytes)?
        }
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => {
            extract_xlsx(bytes)?
        }
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => {
            extract_pptx(bytes)?
        }
        _ => return None,
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(MAX_TEXT_CHARS).collect())
    }
}

fn extract_docx(bytes: &[u8]) -> Option<String> {
    let entries = read_entries(bytes)?;
    let xml = entry_bytes(bytes, &entries, "word/document.xml")?;
    let xml = String::from_utf8_lossy(&xml);
    let mut out = String::new();
    let mut in_text = false;

    for event in tokenize(&xml) {
        match event {
            Event::Start { name, .. } if name == "t" => in_text = true,
            Event::Start {
                name,
                self_closing,
                ..
            } if self_closing && name == "tab" => out.push('\t'),
            Event::Start {
                name,
                self_closing,
                ..
            } if self_closing && name == "br" => out.push('\n'),
            Event::End { name } if name == "t" => in_text = false,
            Event::End { name } if name == "p" => out.push('\n'),
            Event::End { name } if name == "tc" => out.push('\t'),
            Event::Text(text) if in_text => out.push_str(&text),
            _ => {}
        }
    }

    Some(out)
}

fn extract_pptx(bytes: &[u8]) -> Option<String> {
    let entries = read_entries(bytes)?;
    let mut slides: Vec<(u32, String)> = entries
        .keys()
        .filter_map(|name| {
            let number = name
                .strip_prefix("ppt/slides/slide")?
                .strip_suffix(".xml")?
                .parse::<u32>()
                .ok()?;
            Some((number, name.clone()))
        })
        .collect();
    slides.sort();

    let mut out = String::new();
    for (index, (_, name)) in slides.iter().enumerate() {
        let Some(xml) = entry_bytes(bytes, &entries, name) else {
            continue;
        };
        let xml = String::from_utf8_lossy(&xml);
        if index > 0 {
            out.push_str("\n\n");
        }
        let mut in_text = false;
        for event in tokenize(&xml) {
            match event {
                Event::Start { name, .. } if name == "t" => in_text = true,
                Event::End { name } if name == "t" => in_text = false,
                Event::End { name } if name == "p" => out.push('\n'),
                Event::Text(text) if in_text => out.push_str(&text),
                _ => {}
            }
        }
    }

    Some(out)
}

fn extract_xlsx(bytes: &[u8]) -> Option<String> {
    let entries = read_entries(bytes)?;

    let shared = entries
        .get("xl/sharedStrings.xml")
        .and_then(|_| entry_bytes(bytes, &entries, "xl/sharedStrings.xml"))
        .map(|xml| extract_shared_strings(&String::from_utf8_lossy(&xml)))
        .unwrap_or_default();

    let mut sheets: Vec<(u32, String)> = entries
        .keys()
        .filter_map(|name| {
            let number = name
                .strip_prefix("xl/worksheets/sheet")?
                .strip_suffix(".xml")?
                .parse::<u32>()
                .ok()?;
            Some((number, name.clone()))
        })
        .collect();
    sheets.sort();

    let mut out = String::new();
    for (index, (_, name)) in sheets.iter().enumerate() {
        let Some(xml) = entry_bytes(bytes, &entries, name) else {
            continue;
        };
        let xml = String::from_utf8_lossy(&xml);
        if index > 0 {
            out.push_str("\n\n");
        }
        out.push_str(&extract_sheet(&xml, &shared));
    }

    Some(out)
}

fn extract_shared_strings(xml: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut current = String::new();
    let mut in_item = false;
    let mut in_text = false;

    for event in tokenize(xml) {
        match event {
            Event::Start { name, .. } if name == "si" => {
                in_item = true;
                current.clear();
            }
            Event::Start { name, .. } if name == "t" => in_text = true,
            Event::End { name } if name == "t" => in_text = false,
            Event::Text(text) if in_item && in_text => current.push_str(&text),
            Event::End { name } if name == "si" => {
                strings.push(current.clone());
                in_item = false;
            }
            _ => {}
        }
    }

    strings
}

fn extract_sheet(xml: &str, shared: &[String]) -> String {
    let mut out = String::new();
    let mut cells: Vec<String> = Vec::new();
    let mut in_cell = false;
    let mut cell_type = String::new();
    let mut cell_text = String::new();
    let mut in_value = false;

    for event in tokenize(xml) {
        match event {
            Event::Start { name, attrs, .. } if name == "row" => cells.clear(),
            Event::Start { name, attrs, .. } if name == "c" => {
                in_cell = true;
                cell_text.clear();
                cell_type = attrs
                    .iter()
                    .find(|attr| attr.name == "t")
                    .map(|attr| attr.value.clone())
                    .unwrap_or_default();
            }
            Event::Start { name, .. } if name == "v" || name == "t" => {
                in_value = in_cell;
            }
            Event::End { name } if name == "v" || name == "t" => in_value = false,
            Event::Text(text) if in_cell && in_value => cell_text.push_str(&text),
            Event::End { name } if name == "c" => {
                let value = if cell_type == "s" {
                    cell_text
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|index| shared.get(index).cloned())
                        .unwrap_or_default()
                } else {
                    cell_text.trim().to_string()
                };
                cells.push(value.replace(['\t', '\n', '\r'], " "));
                in_cell = false;
            }
            Event::End { name } if name == "row" => {
                out.push_str(&cells.join("\t"));
                out.push('\n');
            }
            _ => {}
        }
    }

    out
}

fn read_entries(bytes: &[u8]) -> Option<HashMap<String, ZipEntry>> {
    let eocd = find_eocd(bytes)?;
    let count = read_u16(bytes, eocd + 10)? as usize;
    let central_offset = read_u32(bytes, eocd + 16)? as usize;
    let mut pos = central_offset;
    let mut entries = HashMap::new();

    for _ in 0..count {
        if bytes.get(pos..pos + 4)? != b"PK\x01\x02" {
            return None;
        }
        let method = read_u16(bytes, pos + 10)?;
        let compressed_size = read_u32(bytes, pos + 20)? as usize;
        let name_len = read_u16(bytes, pos + 28)? as usize;
        let extra_len = read_u16(bytes, pos + 30)? as usize;
        let comment_len = read_u16(bytes, pos + 32)? as usize;
        let local_offset = read_u32(bytes, pos + 42)? as usize;
        let name_start = pos + 46;
        let name_end = name_start.checked_add(name_len)?;
        let name = String::from_utf8_lossy(bytes.get(name_start..name_end)?).to_string();
        entries.insert(
            name,
            ZipEntry {
                method,
                compressed_size,
                local_offset,
            },
        );
        pos = name_end
            .checked_add(extra_len)?
            .checked_add(comment_len)?;
    }

    Some(entries)
}

fn entry_bytes(
    bytes: &[u8],
    entries: &HashMap<String, ZipEntry>,
    name: &str,
) -> Option<Vec<u8>> {
    let entry = entries.get(name)?;
    let offset = entry.local_offset;
    if bytes.get(offset..offset + 4)? != b"PK\x03\x04" {
        return None;
    }
    let name_len = read_u16(bytes, offset + 26)? as usize;
    let extra_len = read_u16(bytes, offset + 28)? as usize;
    let start = offset.checked_add(30)?.checked_add(name_len)?.checked_add(extra_len)?;
    let end = start.checked_add(entry.compressed_size)?;
    let data = bytes.get(start..end)?;

    match entry.method {
        0 => Some(data.to_vec()),
        8 => {
            let mut out = Vec::new();
            DeflateDecoder::new(data)
                .take((MAX_ENTRY_BYTES + 1) as u64)
                .read_to_end(&mut out)
                .ok()?;
            if out.len() > MAX_ENTRY_BYTES {
                None
            } else {
                Some(out)
            }
        }
        _ => None,
    }
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    let start = bytes.len().saturating_sub(65_557);
    let end = bytes.len() - 3;
    (start..end)
        .rev()
        .find(|&index| bytes[index..index + 4] == [0x50, 0x4b, 0x05, 0x06])
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3],
    ]))
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn parse_attrs(input: &str) -> Vec<Attr> {
    let mut attrs = Vec::new();
    let bytes = input.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let name_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && bytes[index] != b'='
        {
            index += 1;
        }
        let name = &input[name_start..index];
        while index < bytes.len()
            && (bytes[index].is_ascii_whitespace() || bytes[index] == b'=')
        {
            index += 1;
        }
        if index >= bytes.len() || (bytes[index] != b'"' && bytes[index] != b'\'') {
            while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            continue;
        }
        let quote = bytes[index];
        index += 1;
        let value_start = index;
        while index < bytes.len() && bytes[index] != quote {
            index += 1;
        }
        let value = decode_entities(&input[value_start..index]);
        if index < bytes.len() {
            index += 1;
        }
        if !name.is_empty() {
            attrs.push(Attr {
                name: local_name(name),
                value,
            });
        }
    }

    attrs
}

fn tokenize(xml: &str) -> Vec<Event> {
    let mut events = Vec::new();
    let bytes = xml.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'<' {
            if xml[index..].starts_with("<!--") {
                if let Some(end) = xml[index + 4..].find("-->") {
                    index += 4 + end + 3;
                    continue;
                }
                break;
            }
            if xml[index..].starts_with("<![CDATA[") {
                if let Some(end) = xml[index + 9..].find("]]>") {
                    events.push(Event::Text(xml[index + 9..index + 9 + end].to_string()));
                    index += 9 + end + 3;
                    continue;
                }
                break;
            }
            if xml[index..].starts_with("<?") {
                if let Some(end) = xml[index + 2..].find("?>") {
                    index += 2 + end + 2;
                    continue;
                }
                break;
            }
            if xml[index..].starts_with("<!") {
                if let Some(end) = xml[index + 2..].find('>') {
                    index += 2 + end + 1;
                    continue;
                }
                break;
            }
            let Some(relative_end) = xml[index + 1..].find('>') else {
                break;
            };
            let end = index + 1 + relative_end;
            let inner = &xml[index + 1..end];
            let closing = inner.starts_with('/');
            let self_closing = inner.trim_end_matches('/').ends_with('/') || inner.ends_with('/');
            let trimmed = if closing {
                inner[1..].trim()
            } else {
                inner.trim_end_matches('/').trim()
            };
            let mut parts = trimmed.splitn(2, char::is_whitespace);
            let raw_name = parts.next().unwrap_or("");
            let name = local_name(raw_name);
            if !name.is_empty() {
                if closing {
                    events.push(Event::End { name });
                } else {
                    events.push(Event::Start {
                        name,
                        attrs: parse_attrs(parts.next().unwrap_or("")),
                        self_closing,
                    });
                }
            }
            index = end + 1;
            continue;
        }

        let next = xml[index..]
            .find('<')
            .map(|offset| index + offset)
            .unwrap_or(xml.len());
        let raw = &xml[index..next];
        if !raw.is_empty() {
            events.push(Event::Text(decode_entities(raw)));
        }
        index = next;
    }

    events
}

fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::new();
    let mut rest = input;

    while let Some(position) = rest.find('&') {
        out.push_str(&rest[..position]);
        let after = &rest[position + 1..];
        let Some(semicolon) = after.find(';') else {
            out.push_str(&rest[position..]);
            return out;
        };
        let entity = &after[..semicolon];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                if let Some(hex) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                } else if let Some(decimal) = entity.strip_prefix('#') {
                    decimal.parse::<u32>().ok().and_then(char::from_u32)
                } else {
                    None
                }
            }
        };

        if let Some(character) = decoded {
            out.push(character);
            rest = &after[semicolon + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }

    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored_zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();

        for (name, content) in files {
            let offset = out.len() as u32;
            let name = name.as_bytes();
            let data = content.as_bytes();
            out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&[0u8; 4]);
            out.extend_from_slice(&[0u8; 4]);
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(data);

            central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&[0u8; 4]);
            central.extend_from_slice(&[0u8; 4]);
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&[0u8; 4]);
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name);
        }

        let central_offset = out.len() as u32;
        let central_size = central.len() as u32;
        out.extend(central);
        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn extracts_docx_paragraphs_and_entities() {
        let xml = r#"<w:document><w:body><w:p><w:r><w:t>Hallo</w:t></w:r><w:r><w:t xml:space="preserve"> Welt &amp; mehr</w:t></w:r></w:p><w:p><w:r><w:t>Zeile 2</w:t></w:r></w:p></w:body></w:document>"#;
        let bytes = stored_zip(&[("word/document.xml", xml)]);
        let text = extract(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            &bytes,
        )
        .unwrap();
        assert_eq!(text, "Hallo Welt & mehr\nZeile 2");
    }

    #[test]
    fn extracts_xlsx_shared_strings_and_numbers() {
        let shared = r#"<sst><si><t>Name</t></si><si><t>Wert</t></si></sst>"#;
        let sheet = r#"<worksheet><sheetData><row><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row><c r="A2" t="inlineStr"><is><t>Ada</t></is></c><c r="B2"><v>42</v></c></row></sheetData></worksheet>"#;
        let bytes = stored_zip(&[
            ("xl/sharedStrings.xml", shared),
            ("xl/worksheets/sheet1.xml", sheet),
        ]);
        let text = extract(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            &bytes,
        )
        .unwrap();
        assert_eq!(text, "Name\tWert\nAda\t42");
    }

    #[test]
    fn extracts_pptx_slides_in_order() {
        let slide1 = r#"<p:sld><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Titel</a:t></a:r></a:p><a:p><a:r><a:t>Punkt 1</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
        let slide2 = r#"<p:sld><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Zweite Folie</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
        let bytes = stored_zip(&[
            ("ppt/slides/slide2.xml", slide2),
            ("ppt/slides/slide1.xml", slide1),
        ]);
        let text = extract(
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            &bytes,
        )
        .unwrap();
        assert!(text.starts_with("Titel\nPunkt 1"));
        assert!(text.ends_with("Zweite Folie"));
    }

    #[test]
    fn rejects_broken_or_unknown_files() {
        assert!(extract(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            b"kein zip"
        )
        .is_none());
        let bytes = stored_zip(&[("word/document.xml", "<w:document/>")]);
        assert!(extract("application/pdf", &bytes).is_none());
    }
}
