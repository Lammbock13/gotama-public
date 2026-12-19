import { useCallback, useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import { GoogleIcon } from "../components/GoogleIcon";
import {
  AlertIcon,
  ChevronLeftIcon,
  PencilIcon,
  PlusIcon,
  RefreshIcon,
  SearchIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import {
  createDoc,
  DesktopError,
  getDoc,
  isDesktop,
  listDocs,
  updateDoc,
  type DocsBlock,
  type DocsDocument,
  type DocsRun,
  type DriveFile,
} from "../lib/desktop";
import { errorText } from "../lib/errors";
import { formatBytes, formatMediumDate, formatNumber } from "../lib/format";
import { consumeDocId, hrefForView } from "../lib/navigation";
import { useConnection } from "../lib/useConnection";

type Phase = "loading" | "ready" | "error" | "disconnected";

const DOCS_MIME = "application/vnd.google-apps.document";

function safeLink(url?: string): string {
  const trimmed = (url ?? "").trim();
  return /^(https?:\/\/|mailto:)/i.test(trimmed) ? trimmed : "";
}

function safeImage(url?: string): string {
  const trimmed = (url ?? "").trim();
  return /^https?:\/\//i.test(trimmed) ? trimmed : "";
}

function alignmentStyle(alignment?: string): CSSProperties | undefined {
  const value = (alignment ?? "").toLowerCase();
  if (value === "center" || value === "right" || value === "justify") {
    return { textAlign: value as CSSProperties["textAlign"] };
  }
  return undefined;
}

function Runs({ runs, fallback }: { runs?: DocsRun[]; fallback?: string }) {
  const items = runs && runs.length > 0 ? runs : fallback ? [{ text: fallback }] : [];
  return (
    <>
      {items.map((run, index) => {
        let node: ReactNode = run.text;
        if (run.strike) node = <s>{node}</s>;
        if (run.underline) node = <u>{node}</u>;
        if (run.italic) node = <em>{node}</em>;
        if (run.bold) node = <strong>{node}</strong>;
        const link = safeLink(run.link);
        if (link) {
          node = (
            <a href={link} target="_blank" rel="noreferrer noopener">
              {node}
            </a>
          );
        }
        return <span key={index}>{node}</span>;
      })}
    </>
  );
}

function DocumentBlocks({ blocks, text }: { blocks?: DocsBlock[]; text: string }) {
  if (!blocks || blocks.length === 0) {
    return text.trim() ? <pre className="docs-content">{text}</pre> : <></>;
  }

  const out: ReactNode[] = [];
  let index = 0;
  while (index < blocks.length) {
    const block = blocks[index];

    if (block.kind === "listItem") {
      const ordered = block.ordered === true;
      const start = index;
      const items: DocsBlock[] = [];
      while (
        index < blocks.length &&
        blocks[index].kind === "listItem" &&
        (blocks[index].ordered === true) === ordered
      ) {
        items.push(blocks[index]);
        index += 1;
      }
      const ListTag = ordered ? "ol" : "ul";
      out.push(
        <ListTag
          key={`list-${start}`}
          className={
            ordered ? "docs-items docs-items--ordered" : "docs-items docs-items--bullet"
          }
        >
          {items.map((item, itemIndex) => (
            <li
              key={`item-${start}-${itemIndex}`}
              className="docs-item"
              style={
                {
                  "--docs-depth": Math.min(4, Math.max(0, item.level ?? 0)),
                  ...alignmentStyle(item.alignment),
                } as CSSProperties
              }
            >
              <Runs runs={item.runs} fallback={item.text} />
            </li>
          ))}
        </ListTag>,
      );
      continue;
    }

    if (block.kind === "image") {
      const uri = safeImage(block.uri);
      if (uri) {
        out.push(
          <figure key={`image-${index}`} className="docs-figure" style={alignmentStyle(block.alignment)}>
            <img src={uri} alt="" loading="lazy" />
          </figure>,
        );
      }
      index += 1;
      continue;
    }

    if (block.kind === "table") {
      const rows = block.rows ?? [];
      out.push(
        <div className="docs-table-wrap" key={`table-${index}`}>
          <table className="docs-table">
            <tbody>
              {rows.map((row, rowIndex) => (
                <tr key={rowIndex}>
                  {row.map((cell, cellIndex) =>
                    rowIndex === 0 ? (
                      <th key={cellIndex} scope="col">
                        {cell}
                      </th>
                    ) : (
                      <td key={cellIndex}>{cell}</td>
                    ),
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
      index += 1;
      continue;
    }

    if (block.kind === "heading") {
      const level = Math.min(3, Math.max(1, block.level ?? 1));
      const Tag = level === 1 ? "h2" : level === 2 ? "h3" : "h4";
      out.push(
        <Tag
          key={`block-${index}`}
          className={`docs-h docs-h--${level}`}
          style={alignmentStyle(block.alignment)}
        >
          <Runs runs={block.runs} fallback={block.text} />
        </Tag>,
      );
    } else if (block.kind === "title") {
      out.push(
        <h2 key={`block-${index}`} className="docs-h docs-h--title" style={alignmentStyle(block.alignment)}>
          <Runs runs={block.runs} fallback={block.text} />
        </h2>,
      );
    } else if (block.kind === "subtitle") {
      out.push(
        <p key={`block-${index}`} className="docs-subtitle" style={alignmentStyle(block.alignment)}>
          <Runs runs={block.runs} fallback={block.text} />
        </p>,
      );
    } else {
      out.push(
        <p key={`block-${index}`} className="docs-paragraph" style={alignmentStyle(block.alignment)}>
          <Runs runs={block.runs} fallback={block.text} />
        </p>,
      );
    }
    index += 1;
  }

  return <div className="docs-page">{out}</div>;
}

interface InlineStyle {
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  link?: string;
}

interface BlockContext {
  kind: "title" | "subtitle" | "heading" | "paragraph" | "listItem";
  level?: number;
  ordered?: boolean;
  alignment?: string;
}

function runsToNodes(runs?: DocsRun[], fallback?: string): Node[] {
  const items = runs && runs.length > 0 ? runs : fallback ? [{ text: fallback }] : [];
  const nodes: Node[] = [];
  for (const run of items) {
    let node: Node = document.createTextNode(run.text);
    const wrap = (tag: string) => {
      const el = document.createElement(tag);
      el.appendChild(node);
      node = el;
    };
    if (run.strike) wrap("s");
    if (run.underline) wrap("u");
    if (run.italic) wrap("em");
    if (run.bold) wrap("strong");
    const link = safeLink(run.link);
    if (link) {
      const a = document.createElement("a");
      a.href = link;
      a.target = "_blank";
      a.rel = "noreferrer noopener";
      a.appendChild(node);
      node = a;
    }
    nodes.push(node);
  }
  return nodes;
}

/** Baut den Inhalt des Bearbeiters als DOM-Knoten auf, ohne HTML-Strings. */
function buildEditorDom(blocks: DocsBlock[]): Node[] {
  const out: Node[] = [];
  const applyMeta = (el: HTMLElement, block: DocsBlock) => {
    const align = alignmentStyle(block.alignment);
    if (align?.textAlign) el.style.textAlign = String(align.textAlign);
    if (block.kind === "title") el.dataset.kind = "title";
    if (block.kind === "subtitle") el.dataset.kind = "subtitle";
    for (const node of runsToNodes(block.runs, block.text)) el.appendChild(node);
  };

  let index = 0;
  while (index < blocks.length) {
    const block = blocks[index];
    if (block.kind === "listItem") {
      const ordered = block.ordered === true;
      const list = document.createElement(ordered ? "ol" : "ul");
      while (
        index < blocks.length &&
        blocks[index].kind === "listItem" &&
        (blocks[index].ordered === true) === ordered
      ) {
        const item = blocks[index];
        const li = document.createElement("li");
        applyMeta(li, item);
        if (item.level && item.level > 0) li.dataset.level = String(item.level);
        list.appendChild(li);
        index += 1;
      }
      out.push(list);
      continue;
    }
    if (block.kind === "image") {
      const uri = safeImage(block.uri);
      if (uri) {
        const figure = document.createElement("figure");
        figure.className = "docs-figure";
        const align = alignmentStyle(block.alignment);
        if (align?.textAlign) figure.style.textAlign = String(align.textAlign);
        const img = document.createElement("img");
        img.src = uri;
        img.alt = "";
        img.loading = "lazy";
        figure.appendChild(img);
        out.push(figure);
      }
      index += 1;
      continue;
    }
    if (block.kind === "heading") {
      const level = Math.min(3, Math.max(1, block.level ?? 1));
      const el = document.createElement(`h${level}`);
      el.className = `docs-h docs-h--${level}`;
      el.dataset.level = String(block.level ?? level);
      applyMeta(el, block);
      out.push(el);
    } else if (block.kind === "title") {
      const el = document.createElement("p");
      el.className = "docs-h docs-h--title";
      applyMeta(el, block);
      out.push(el);
    } else if (block.kind === "subtitle") {
      const el = document.createElement("p");
      el.className = "docs-subtitle";
      applyMeta(el, block);
      out.push(el);
    } else if (block.kind === "paragraph") {
      const el = document.createElement("p");
      el.className = "docs-paragraph";
      applyMeta(el, block);
      out.push(el);
    }
    index += 1;
  }
  return out;
}

const BLOCK_TAGS = new Set([
  "P",
  "DIV",
  "SECTION",
  "ARTICLE",
  "BLOCKQUOTE",
  "PRE",
  "FIGURE",
  "H1",
  "H2",
  "H3",
  "H4",
  "H5",
  "H6",
  "UL",
  "OL",
]);

/** Liest die bearbeitete Oberfläche in Blöcke für die Docs API ein. */
function domToBlocks(root: HTMLElement): DocsBlock[] {
  const blocks: DocsBlock[] = [];

  const pushRun = (list: DocsRun[], text: string, style: InlineStyle) => {
    const cleaned = text.replace(/\u00a0/g, " ").replace(/[\r\n]/g, " ");
    if (!cleaned) return;
    const run: DocsRun = { text: cleaned };
    if (style.bold) run.bold = true;
    if (style.italic) run.italic = true;
    if (style.underline) run.underline = true;
    if (style.strike) run.strike = true;
    const link = safeLink(style.link);
    if (link) run.link = link;
    const last = list[list.length - 1];
    if (
      last &&
      !!last.bold === !!run.bold &&
      !!last.italic === !!run.italic &&
      !!last.underline === !!run.underline &&
      !!last.strike === !!run.strike &&
      (last.link ?? "") === (run.link ?? "")
    ) {
      last.text += run.text;
    } else {
      list.push(run);
    }
  };

  const alignmentOf = (el: HTMLElement): string | undefined => {
    const raw = (el.style.textAlign || el.getAttribute("align") || "").toLowerCase();
    if (raw === "center") return "CENTER";
    if (raw === "right" || raw === "end") return "RIGHT";
    if (raw === "justify") return "JUSTIFIED";
    if (raw === "left" || raw === "start") return "LEFT";
    return undefined;
  };

  const styleFromElement = (el: HTMLElement, inherited: InlineStyle): InlineStyle => {
    const tag = el.tagName;
    const next: InlineStyle = { ...inherited };
    if (tag === "STRONG" || tag === "B") next.bold = true;
    if (tag === "EM" || tag === "I") next.italic = true;
    if (tag === "U" || tag === "INS") next.underline = true;
    if (tag === "S" || tag === "STRIKE" || tag === "DEL") next.strike = true;
    if (el.style.fontWeight === "bold" || Number(el.style.fontWeight) >= 600) next.bold = true;
    if (el.style.fontStyle === "italic") next.italic = true;
    const decoration = `${el.style.textDecorationLine ?? ""} ${el.style.textDecoration ?? ""}`;
    if (decoration.includes("underline")) next.underline = true;
    if (decoration.includes("line-through")) next.strike = true;
    if (tag === "A") {
      const href = safeLink(el.getAttribute("href") ?? "");
      if (href) next.link = href;
    }
    return next;
  };

  const processInline = (nodes: Node[], ctx: BlockContext) => {
    let runs: DocsRun[] = [];
    let emitted = false;

    const flush = (force: boolean) => {
      if (runs.length === 0 && !force) return;
      const block: DocsBlock = { kind: ctx.kind };
      if (ctx.kind === "heading") block.level = ctx.level ?? 1;
      if (ctx.kind === "listItem") {
        block.ordered = ctx.ordered === true;
        if (ctx.level) block.level = ctx.level;
      }
      if (ctx.alignment) block.alignment = ctx.alignment as DocsBlock["alignment"];
      if (runs.length > 0) {
        block.runs = runs;
        block.text = runs.map((run) => run.text).join("");
      }
      blocks.push(block);
      runs = [];
      emitted = true;
    };

    const walk = (node: Node, inherited: InlineStyle) => {
      if (node.nodeType === Node.TEXT_NODE) {
        pushRun(runs, node.textContent ?? "", inherited);
        return;
      }
      if (node.nodeType !== Node.ELEMENT_NODE) return;
      const el = node as HTMLElement;
      const tag = el.tagName;
      if (tag === "BR") {
        flush(runs.length > 0 || !emitted);
        return;
      }
      if (tag === "IMG") {
        const uri = safeImage(el.getAttribute("src") ?? "");
        flush(false);
        if (uri) {
          const imageBlock: DocsBlock = { kind: "image", uri };
          if (ctx.alignment) imageBlock.alignment = ctx.alignment as DocsBlock["alignment"];
          blocks.push(imageBlock);
          emitted = true;
        }
        return;
      }
      if (tag === "UL" || tag === "OL") return;
      const next = styleFromElement(el, inherited);
      for (const child of Array.from(el.childNodes)) walk(child, next);
    };

    for (const node of nodes) walk(node, {});
    if (runs.length > 0 || !emitted) flush(true);
  };

  const processList = (
    list: HTMLElement,
    ordered: boolean,
    level: number,
    inheritedAlignment?: string,
  ) => {
    for (const child of Array.from(list.children)) {
      if (child.tagName !== "LI") continue;
      const li = child as HTMLElement;
      const nested: HTMLElement[] = [];
      const inlineNodes: Node[] = [];
      for (const node of Array.from(li.childNodes)) {
        if (node.nodeType === Node.ELEMENT_NODE) {
          const tag = (node as HTMLElement).tagName;
          if (tag === "UL" || tag === "OL") {
            nested.push(node as HTMLElement);
            continue;
          }
        }
        inlineNodes.push(node);
      }
      processInline(inlineNodes, {
        kind: "listItem",
        ordered,
        level: Math.min(8, level),
        alignment: alignmentOf(li) ?? inheritedAlignment,
      });
      for (const sub of nested) {
        processList(sub, sub.tagName === "OL", Math.min(8, level + 1), alignmentOf(li) ?? inheritedAlignment);
      }
    }
  };

  const hasBlockChild = (el: HTMLElement) =>
    Array.from(el.children).some((child) => BLOCK_TAGS.has(child.tagName));

  const contextForBlock = (el: HTMLElement, inheritedAlignment?: string): BlockContext => {
    const tag = el.tagName;
    const alignment = alignmentOf(el) ?? inheritedAlignment;
    if (el.dataset.kind === "title") return { kind: "title", alignment };
    if (el.dataset.kind === "subtitle") return { kind: "subtitle", alignment };
    if (/^H[1-6]$/.test(tag)) {
      const fromData = Number(el.dataset.level);
      const level =
        Number.isFinite(fromData) && fromData >= 1 ? Math.min(6, fromData) : Number(tag.slice(1));
      return { kind: "heading", level, alignment };
    }
    return { kind: "paragraph", alignment };
  };

  const processContainer = (container: Node, inheritedAlignment?: string) => {
    let batch: Node[] = [];
    const flushBatch = () => {
      if (batch.length === 0) return;
      processInline(batch, { kind: "paragraph", alignment: inheritedAlignment });
      batch = [];
    };
    for (const child of Array.from(container.childNodes)) {
      if (child.nodeType === Node.ELEMENT_NODE) {
        const el = child as HTMLElement;
        const tag = el.tagName;
        if (tag === "UL" || tag === "OL") {
          flushBatch();
          processList(el, tag === "OL", 0, inheritedAlignment);
          continue;
        }
        if (BLOCK_TAGS.has(tag)) {
          flushBatch();
          if (hasBlockChild(el) && tag !== "FIGURE") {
            processContainer(el, alignmentOf(el) ?? inheritedAlignment);
          } else {
            processInline(Array.from(el.childNodes), contextForBlock(el, inheritedAlignment));
          }
          continue;
        }
        batch.push(child);
      } else if (child.nodeType === Node.TEXT_NODE) {
        batch.push(child);
      }
    }
    flushBatch();
  };

  processContainer(root);
  return blocks;
}

function DocsEditor({
  doc,
  saving,
  saveError,
  onCancel,
  onSave,
}: {
  doc: DocsDocument;
  saving: boolean;
  saveError: unknown | null;
  onCancel: () => void;
  onSave: (blocks: DocsBlock[]) => void;
}) {
  const { t } = useTranslation();
  const editorRef = useRef<HTMLDivElement>(null);
  const savedRange = useRef<Range | null>(null);
  const [initialBlocks] = useState<DocsBlock[]>(() => {
    if (doc.blocks && doc.blocks.length > 0) return doc.blocks;
    if (!doc.text) return [];
    return doc.text.split("\n").map((line) => ({ kind: "paragraph", runs: [{ text: line }] }));
  });
  const [linkOpen, setLinkOpen] = useState(false);
  const [linkUrl, setLinkUrl] = useState("");
  const [imageOpen, setImageOpen] = useState(false);
  const [imageUrl, setImageUrl] = useState("");
  const [toolError, setToolError] = useState<string | null>(null);

  useEffect(() => {
    const host = editorRef.current;
    if (!host) return;
    host.replaceChildren(...buildEditorDom(initialBlocks));
  }, [initialBlocks]);

  const focusHost = () => editorRef.current?.focus();

  const runCommand = (command: string, value?: string) => {
    focusHost();
    document.execCommand(command, false, value);
  };

  const saveSelection = () => {
    const host = editorRef.current;
    const selection = window.getSelection();
    if (!host || !selection || selection.rangeCount === 0) return;
    const range = selection.getRangeAt(0);
    if (host.contains(range.commonAncestorContainer)) {
      savedRange.current = range.cloneRange();
    }
  };

  const restoreSelection = () => {
    const host = editorRef.current;
    if (!host) return;
    host.focus();
    if (savedRange.current && host.contains(savedRange.current.commonAncestorContainer)) {
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(savedRange.current);
      return;
    }
    const range = document.createRange();
    range.selectNodeContents(host);
    range.collapse(false);
    const selection = window.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
  };

  const toolButton = (
    label: string,
    title: string,
    command: string,
    value?: string,
    className = "docs-tool",
  ) => (
    <button
      type="button"
      className={className}
      title={title}
      aria-label={title}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => runCommand(command, value)}
    >
      {label}
    </button>
  );

  const applyLink = () => {
    const url = linkUrl.trim();
    if (url && !safeLink(url)) {
      setToolError(t("docs.editor.linkInvalid"));
      return;
    }
    restoreSelection();
    document.execCommand(url ? "createLink" : "unlink", false, url || undefined);
    setLinkOpen(false);
    setLinkUrl("");
    setToolError(null);
  };

  const removeLink = () => {
    restoreSelection();
    document.execCommand("unlink", false, undefined);
    setLinkOpen(false);
    setLinkUrl("");
    setToolError(null);
  };

  const applyImage = () => {
    const url = imageUrl.trim();
    if (!safeImage(url)) {
      setToolError(t("docs.editor.imageInvalid"));
      return;
    }
    restoreSelection();
    document.execCommand("insertImage", false, url);
    setImageOpen(false);
    setImageUrl("");
    setToolError(null);
  };

  return (
    <div className="docs-editor">
      <p className="setting__note">{t("docs.editor.hint")}</p>
      <div className="docs-editor__toolbar" role="toolbar" aria-label={t("docs.editor.toolbar")}>
        <div className="docs-tool-group">
          {toolButton("B", t("docs.editor.bold"), "bold", undefined, "docs-tool docs-tool--bold")}
          {toolButton("I", t("docs.editor.italic"), "italic", undefined, "docs-tool docs-tool--italic")}
          {toolButton("U", t("docs.editor.underline"), "underline", undefined, "docs-tool docs-tool--underline")}
          {toolButton("S", t("docs.editor.strike"), "strikeThrough", undefined, "docs-tool docs-tool--strike")}
        </div>
        <div className="docs-tool-group">
          {toolButton(t("docs.editor.paragraph"), t("docs.editor.paragraph"), "formatBlock", "<p>")}
          {toolButton("H1", t("docs.editor.heading", { level: 1 }), "formatBlock", "<h1>")}
          {toolButton("H2", t("docs.editor.heading", { level: 2 }), "formatBlock", "<h2>")}
          {toolButton("H3", t("docs.editor.heading", { level: 3 }), "formatBlock", "<h3>")}
        </div>
        <div className="docs-tool-group">
          {toolButton("•", t("docs.editor.bulletList"), "insertUnorderedList", undefined, "docs-tool docs-tool--icon")}
          {toolButton("1.", t("docs.editor.orderedList"), "insertOrderedList", undefined, "docs-tool docs-tool--icon")}
        </div>
        <div className="docs-tool-group">
          {toolButton(t("docs.editor.alignLeftShort"), t("docs.editor.alignLeft"), "justifyLeft")}
          {toolButton(t("docs.editor.alignCenterShort"), t("docs.editor.alignCenter"), "justifyCenter")}
          {toolButton(t("docs.editor.alignRightShort"), t("docs.editor.alignRight"), "justifyRight")}
        </div>
        <div className="docs-tool-group">
          <button
            type="button"
            className="docs-tool"
            title={t("docs.editor.link")}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => {
              saveSelection();
              setImageOpen(false);
              setToolError(null);
              setLinkOpen((open) => !open);
            }}
          >
            {t("docs.editor.link")}
          </button>
          <button
            type="button"
            className="docs-tool"
            title={t("docs.editor.image")}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => {
              saveSelection();
              setLinkOpen(false);
              setToolError(null);
              setImageOpen((open) => !open);
            }}
          >
            {t("docs.editor.image")}
          </button>
        </div>
      </div>
      {toolError ? (
        <p className="docs-editor__error" role="alert">
          {toolError}
        </p>
      ) : null}
      {linkOpen ? (
        <div className="docs-tool-row">
          <input
            className="input"
            type="url"
            value={linkUrl}
            onChange={(event) => setLinkUrl(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                applyLink();
              }
            }}
            placeholder={t("docs.editor.linkPlaceholder")}
            aria-label={t("docs.editor.linkPlaceholder")}
          />
          <button type="button" className="btn btn--primary btn--sm" onClick={applyLink}>
            {t("docs.editor.linkApply")}
          </button>
          <button type="button" className="btn btn--ghost btn--sm" onClick={removeLink}>
            {t("docs.editor.linkRemove")}
          </button>
        </div>
      ) : null}
      {imageOpen ? (
        <div className="docs-tool-row docs-tool-row--stack">
          <div className="docs-tool-row__line">
            <input
              className="input"
              type="url"
              value={imageUrl}
              onChange={(event) => setImageUrl(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  applyImage();
                }
              }}
              placeholder={t("docs.editor.imagePlaceholder")}
              aria-label={t("docs.editor.imagePlaceholder")}
            />
            <button type="button" className="btn btn--primary btn--sm" onClick={applyImage}>
              {t("docs.editor.imageApply")}
            </button>
          </div>
          <p className="setting__note">{t("docs.editor.imageHint")}</p>
        </div>
      ) : null}
      <div
        ref={editorRef}
        className="docs-editor__page docs-page"
        contentEditable
        suppressContentEditableWarning
        role="textbox"
        aria-multiline="true"
        aria-label={doc.title || t("docs.unnamed")}
        spellCheck
      />
      {saveError ? (
        <p className="setting__note" role="alert">
          {errorText(saveError, t, "docs.saveFailed")}
        </p>
      ) : null}
      <div className="composer__actions docs-editor__actions">
        <button className="btn btn--ghost btn--sm" type="button" onClick={onCancel} disabled={saving}>
          {t("common.cancel")}
        </button>
        <button
          className="btn btn--primary btn--sm"
          type="button"
          onClick={() => {
            const host = editorRef.current;
            if (host) onSave(domToBlocks(host));
          }}
          disabled={saving}
        >
          {saving ? t("docs.saving") : t("docs.save")}
        </button>
      </div>
    </div>
  );
}

export function DocsPage() {
  const { t } = useTranslation();
  const desktop = isDesktop();
  const { status, ready } = useConnection();
  const connected = status?.connected ?? false;

  const [docs, setDocs] = useState<DriveFile[]>([]);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [query, setQuery] = useState("");

  const [selectedId, setSelectedId] = useState<string | null>(() => consumeDocId());
  const [document, setDocument] = useState<DocsDocument | null>(null);
  const [docLoading, setDocLoading] = useState(false);
  const [docError, setDocError] = useState<unknown | null>(null);
  const [editing, setEditing] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<unknown | null>(null);

  const [createOpen, setCreateOpen] = useState(false);
  const [createTitle, setCreateTitle] = useState("");
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<unknown | null>(null);

  useEffect(() => {
    if (!ready) return;
    if (!desktop || !connected) {
      setPhase("disconnected");
      setDocs([]);
    }
  }, [ready, desktop, connected]);

  const loadDocs = useCallback(async (refresh = false) => {
    if (!desktop || !connected) return;
    if (!refresh) setPhase("loading");
    setError(null);
    try {
      const result = await listDocs(refresh);
      setDocs(result.data);
      setPhase("ready");
      if (!refresh && result.fromCache && result.stale) {
        void listDocs(true)
          .then((fresh) => setDocs(fresh.data))
          .catch(() => {
            // Lokale Liste bleibt stehen.
          });
      }
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
      } else {
        setError(caught);
        setPhase("error");
      }
    }
  }, [desktop, connected]);

  useEffect(() => {
    if (!ready || !connected || !desktop) return;
    void loadDocs();
  }, [ready, connected, desktop, loadDocs]);

  const loadDocument = useCallback(async (id: string, refresh = false) => {
    setDocLoading(true);
    setDocError(null);
    if (refresh) setDocument(null);
    try {
      const result = await getDoc(id, refresh);
      setDocument(result.data);
      setDocLoading(false);
      if (!refresh && result.fromCache && result.stale) {
        void getDoc(id, true)
          .then((fresh) => {
            setDocument((current) =>
              current && current.documentId === fresh.data.documentId ? fresh.data : current,
            );
          })
          .catch(() => {
            // Lokaler Inhalt bleibt stehen.
          });
      }
    } catch (caught) {
      setDocLoading(false);
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setSelectedId(null);
        setPhase("disconnected");
      } else {
        setDocError(caught);
      }
    }
  }, []);

  useEffect(() => {
    if (!selectedId || !ready || !connected || !desktop) return;
    void loadDocument(selectedId);
  }, [selectedId, ready, connected, desktop, loadDocument]);

  const openDoc = (id: string) => {
    setEditing(false);
    setSaveError(null);
    setSelectedId(id);
  };

  const closeDoc = () => {
    setSelectedId(null);
    setDocument(null);
    setDocError(null);
    setEditing(false);
    setSaveError(null);
  };

  const saveDocument = async (blocks: DocsBlock[]) => {
    if (!document || !selectedId) return;
    setSaving(true);
    setSaveError(null);
    try {
      const updated = await updateDoc(selectedId, blocks);
      setDocument(updated);
      setEditing(false);
    } catch (caught) {
      setSaveError(caught);
    } finally {
      setSaving(false);
    }
  };

  const openCreate = () => {
    setCreateTitle("");
    setCreateError(null);
    setCreateOpen(true);
  };

  const closeCreate = useCallback(() => {
    if (creating) return;
    setCreateOpen(false);
    setCreateError(null);
  }, [creating]);

  const submitCreate = async () => {
    const title = createTitle.trim();
    if (!title || creating) return;
    setCreating(true);
    setCreateError(null);
    try {
      const created = await createDoc(title);
      setCreateOpen(false);
      setQuery("");
      setDocs((current) => [
        {
          id: created.documentId,
          name: created.title || title,
          mimeType: DOCS_MIME,
          modified: new Date().toISOString(),
          size: null,
          parents: ["root"],
        },
        ...current.filter((entry) => entry.id !== created.documentId),
      ]);
      setSaveError(null);
      setDocument(created);
      setEditing(true);
      setDocError(null);
      setSelectedId(created.documentId);
    } catch (caught) {
      setCreateError(caught);
    } finally {
      setCreating(false);
    }
  };

  if (selectedId) {
    const hasContent = Boolean(
      document &&
        (document.text.trim().length > 0 ||
          (document.blocks && document.blocks.length > 0)),
    );

    return (
      <div className="docs-view">
        <div className="page-toolbar docs-doc-toolbar">
          <button className="btn btn--secondary btn--sm" type="button" onClick={closeDoc}>
            <ChevronLeftIcon size={15} />
            {t("common.back")}
          </button>
          {document && !editing && document.editable ? (
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={() => {
                setSaveError(null);
                setEditing(true);
              }}
            >
              <PencilIcon size={15} />
              {t("docs.edit")}
            </button>
          ) : null}
        </div>

        {docError ? (
          <div className="banner banner--danger" role="alert">
            <span className="banner__icon">
              <AlertIcon size={18} />
            </span>
            <div className="banner__main">
              <p className="banner__text">{errorText(docError, t, "docs.loadFailed")}</p>
              <button
                className="btn btn--secondary btn--sm"
                type="button"
                onClick={() => selectedId && void loadDocument(selectedId)}
              >
                {t("common.retry")}
              </button>
            </div>
          </div>
        ) : docLoading || !document ? (
          <div className="skeleton-list" aria-busy="true" aria-label={t("docs.loadingLabel")}>
            <div className="skeleton skeleton--title" />
            <div className="skeleton" />
            <div className="skeleton" />
          </div>
        ) : (
          <Panel
            title={document.title || t("docs.unnamed")}
            hint={document.editable ? t("docs.editableHint") : t("docs.readOnlyHint")}
          >
            {editing ? (
              <DocsEditor
                doc={document}
                saving={saving}
                saveError={saveError}
                onCancel={() => {
                  setSaveError(null);
                  setEditing(false);
                }}
                onSave={(blocks) => void saveDocument(blocks)}
              />
            ) : (
              <>
                {!document.editable ? (
                  <p className="setting__note docs-note">{t("docs.complex")}</p>
                ) : null}
                {hasContent ? (
                  <DocumentBlocks blocks={document.blocks} text={document.text} />
                ) : (
                  <EmptyState
                    icon={<GoogleIcon service="docs" size={24} />}
                    title={t("docs.emptyDocument.title")}
                    text={t("docs.emptyDocument.text")}
                  />
                )}
              </>
            )}
          </Panel>
        )}
      </div>
    );
  }

  const normalizedQuery = query.trim().toLowerCase();
  const filteredDocs = normalizedQuery
    ? docs.filter((file) => (file.name || t("docs.unnamed")).toLowerCase().includes(normalizedQuery))
    : docs;
  const documentCount = filteredDocs.length;

  return (
    <div className="docs-view">
      {connected ? (
        <div className="docs-toolbar">
          <label className="search docs-search">
            <SearchIcon size={16} />
            <input
              className="search__input"
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("docs.search")}
              aria-label={t("docs.search")}
            />
          </label>
          <div className="docs-toolbar__actions">
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={openCreate}
            >
              <PlusIcon size={15} />
              {t("docs.newDocument")}
            </button>
            <button
              className="btn btn--secondary btn--sm"
              type="button"
              onClick={() => void loadDocs(true)}
              disabled={phase === "loading"}
            >
              <RefreshIcon size={15} />
              {phase === "loading" ? t("common.loading") : t("common.refresh")}
            </button>
          </div>
        </div>
      ) : null}

      {error ? (
        <div className="banner banner--danger" role="alert">
          <span className="banner__icon">
            <AlertIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__text">{errorText(error, t, "docs.loadFailed")}</p>
            <button
              className="btn btn--secondary btn--sm"
              type="button"
              onClick={() => void loadDocs(true)}
            >
              {t("common.retry")}
            </button>
          </div>
        </div>
      ) : null}

      {!desktop ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("common.desktopOnlyTitle")}
            text={t("docs.browserOnly")}
          />
        </Panel>
      ) : phase === "disconnected" ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("common.disconnected")}
            text={t("docs.disconnected")}
            action={
              <a className="btn btn--primary" href={hrefForView("settings")}>
                {t("common.toSettings")}
              </a>
            }
          />
        </Panel>
      ) : phase === "loading" && docs.length === 0 ? (
        <div className="skeleton-list" aria-busy="true" aria-label={t("docs.loadingLabel")}>
          <div className="skeleton" />
          <div className="skeleton" />
          <div className="skeleton" />
        </div>
      ) : phase === "error" && docs.length === 0 ? null : docs.length === 0 ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("docs.empty.title")}
            text={t("docs.empty.text")}
            action={
              <a className="btn btn--secondary btn--sm" href={hrefForView("drive")}>
                {t("docs.toDrive")}
              </a>
            }
          />
        </Panel>
      ) : filteredDocs.length === 0 ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("docs.noResults.title")}
            text={t("docs.noResults.text")}
            action={
              <button
                className="btn btn--secondary btn--sm"
                type="button"
                onClick={() => setQuery("")}
              >
                {t("docs.clearSearch")}
              </button>
            }
          />
        </Panel>
      ) : (
        <Panel
          title={t("docs.documents")}
          hint={t("docs.count", {
            count: documentCount,
            formattedCount: formatNumber(documentCount),
          })}
          flush
        >
          <ul className="docs-list">
            {filteredDocs.map((file) => (
              <li key={file.id}>
                <button
                  type="button"
                  className="docs-row docs-row--button"
                  onClick={() => openDoc(file.id)}
                >
                  <span className="docs-row__icon">
                    <GoogleIcon service="docs" size={22} />
                  </span>
                  <span className="docs-row__main">
                    <span className="docs-row__name">{file.name || t("docs.unnamed")}</span>
                    <span className="docs-row__meta">
                      {t("docs.documents")}
                      {file.modified
                        ? ` · ${t("common.modified", {
                            date: formatMediumDate(file.modified),
                          })}`
                        : ""}
                    </span>
                  </span>
                  <span className="docs-row__size">{formatBytes(file.size)}</span>
                </button>
              </li>
            ))}
          </ul>
        </Panel>
      )}

      <Dialog
        open={createOpen}
        title={t("docs.newDocumentTitle")}
        onClose={closeCreate}
        actions={
          <>
            <button
              className="btn btn--ghost btn--sm"
              type="button"
              onClick={closeCreate}
              disabled={creating}
            >
              {t("common.cancel")}
            </button>
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={() => void submitCreate()}
              disabled={creating || createTitle.trim().length === 0}
            >
              {creating ? t("docs.creating") : t("docs.create")}
            </button>
          </>
        }
      >
        <div className="field">
          <label className="field__label" htmlFor="docs-new-title">
            {t("docs.titleLabel")}
          </label>
          <input
            id="docs-new-title"
            className="input"
            type="text"
            value={createTitle}
            maxLength={200}
            onChange={(event) => setCreateTitle(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void submitCreate();
              }
            }}
            placeholder={t("docs.titlePlaceholder")}
            data-autofocus
          />
          {createError ? (
            <p className="setting__note" role="alert">
              {errorText(createError, t, "docs.createFailed")}
            </p>
          ) : null}
        </div>
      </Dialog>
    </div>
  );
}
