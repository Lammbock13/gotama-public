use crate::error::{
    api_error, cancelled, consent_denied, invalid_response, state_mismatch, timeout, AppResult,
    ErrorDto,
};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Fester Pfad des Loopback-Callbacks. Google erlaubt bei Desktop-Clients
/// beliebige Ports auf 127.0.0.1, aber keinen beliebigen Pfad, den wir nicht
/// selbst kontrollieren.
pub const CALLBACK_PATH: &str = "/oauth2/callback";

/// Pfad des Rücksprungs über das Custom Scheme auf Android.
pub const ANDROID_CALLBACK_PATH: &str = "/oauth2redirect";

const MAX_REQUEST_BYTES: usize = 8 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(20);
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(2);

const SUCCESS_PAGE: &str = "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Gotama</title></head><body style=\"font-family:system-ui,sans-serif;background:#f4f1ea;color:#2c2733;margin:0;display:grid;place-items:center;min-height:100vh\"><main style=\"max-width:26rem;padding:2rem;text-align:center\"><h1 style=\"font-size:1.25rem\">Verbindung hergestellt</h1><p>Du kannst dieses Browserfenster schlie&szlig;en und zu Gotama zur&uuml;ckkehren.</p></main></body></html>";

const ERROR_PAGE: &str = "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Gotama</title></head><body style=\"font-family:system-ui,sans-serif;background:#f4f1ea;color:#2c2733;margin:0;display:grid;place-items:center;min-height:100vh\"><main style=\"max-width:26rem;padding:2rem;text-align:center\"><h1 style=\"font-size:1.25rem\">Anmeldung nicht abgeschlossen</h1><p>Die R&uuml;ckmeldung konnte nicht zugeordnet werden. Kehre zu Gotama zur&uuml;ck und starte die Verbindung erneut.</p></main></body></html>";

/// Ergebnis der Prüfung eines Callback-Ziels (`/oauth2/callback?...`).
pub fn validate_callback(target: &str, expected_state: &str) -> AppResult<String> {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    if path != CALLBACK_PATH {
        return Err(invalid_response());
    }

    validate_callback_query(query, expected_state)
}

/// Prüft den vollständigen Rücksprung-Link einer Android-Anmeldung
/// (`com.googleusercontent.apps.…:/oauth2redirect?…`).
pub fn validate_redirect_url(
    raw_url: &str,
    expected_scheme: &str,
    expected_state: &str,
) -> AppResult<String> {
    let parsed = url::Url::parse(raw_url).map_err(|_| invalid_response())?;
    if parsed.scheme() != expected_scheme || parsed.path() != ANDROID_CALLBACK_PATH {
        return Err(invalid_response());
    }

    validate_callback_query(parsed.query().unwrap_or(""), expected_state)
}

fn validate_callback_query(query: &str, expected_state: &str) -> AppResult<String> {
    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;

    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "error" => error = Some(value.into_owned()),
            _ => {}
        }
    }

    if let Some(error) = error {
        return Err(match error.as_str() {
            "access_denied" => consent_denied(),
            _ => api_error(),
        });
    }

    let state = state.ok_or_else(state_mismatch)?;
    if !crate::oauth::state::constant_time_eq(state.as_bytes(), expected_state.as_bytes()) {
        return Err(state_mismatch());
    }

    let code = code.ok_or_else(invalid_response)?;
    if code.is_empty() {
        return Err(invalid_response());
    }

    Ok(code)
}

/// Lokaler HTTP-Server auf 127.0.0.1 mit dynamischem Port.
pub struct LoopbackServer {
    listener: TcpListener,
    port: u16,
}

impl LoopbackServer {
    pub fn bind() -> AppResult<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|_| ErrorDto::new("callback_port_open_failed"))?;
        let port = listener
            .local_addr()
            .map_err(|_| ErrorDto::new("callback_port_unreadable"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|_| ErrorDto::new("callback_port_not_ready"))?;

        Ok(Self { listener, port })
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port, CALLBACK_PATH)
    }

    /// Wartet auf genau eine gültige Callback-Anfrage. Andere Anfragen des
    /// Browsers (zum Beispiel `/favicon.ico`) werden beantwortet und verworfen.
    #[cfg(test)]
    pub fn wait_for_code(&self, expected_state: &str, limit: Duration) -> AppResult<String> {
        self.wait_for_code_cancellable(expected_state, limit, None)
    }

    /// Wie `wait_for_code`, endet aber zusätzlich, sobald `cancel` gesetzt ist.
    /// Der Aufruf prüft den Merker etwa alle 20 ms.
    pub fn wait_for_code_cancellable(
        &self,
        expected_state: &str,
        limit: Duration,
        cancel: Option<&AtomicBool>,
    ) -> AppResult<String> {
        let deadline = Instant::now() + limit;

        loop {
            if cancel
                .map(|flag| flag.load(Ordering::Relaxed))
                .unwrap_or(false)
            {
                return Err(cancelled());
            }

            if Instant::now() >= deadline {
                return Err(timeout());
            }

            match self.listener.accept() {
                Ok((mut stream, peer)) => {
                    if !peer.ip().is_loopback() {
                        respond(&mut stream, 403, "Forbidden", "");
                        continue;
                    }

                    let Some((method, target)) = read_request(&mut stream) else {
                        respond(&mut stream, 400, "Bad Request", "");
                        continue;
                    };

                    if method != "GET" {
                        respond(&mut stream, 405, "Method Not Allowed", "");
                        continue;
                    }

                    let path = target.split('?').next().unwrap_or("");
                    if path != CALLBACK_PATH {
                        respond(&mut stream, 404, "Not Found", "");
                        continue;
                    }

                    match validate_callback(&target, expected_state) {
                        Ok(code) => {
                            respond_html(&mut stream, 200, SUCCESS_PAGE);
                            return Ok(code);
                        }
                        Err(error) => {
                            respond_html(&mut stream, 400, ERROR_PAGE);
                            return Err(error);
                        }
                    }
                }
                Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(POLL_INTERVAL);
                }
                Err(_) => return Err(ErrorDto::new("callback_port_failed")),
            }
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let _ = stream.set_read_timeout(Some(CONNECTION_TIMEOUT));

    let mut buffer = Vec::with_capacity(512);
    let mut chunk = [0u8; 512];

    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                buffer.extend_from_slice(&chunk[..count]);
                if buffer.len() > MAX_REQUEST_BYTES {
                    return None;
                }
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let text = String::from_utf8_lossy(&buffer);
    let mut lines = text.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let version = parts.next()?;

    if !version.starts_with("HTTP/") {
        return None;
    }

    Some((method, target))
}

fn respond(stream: &mut TcpStream, status: u16, reason: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn respond_html(stream: &mut TcpStream, status: u16, body: &str) {
    let reason = if status == 200 { "OK" } else { "Bad Request" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// Hilfsfunktion für Tests: sendet eine Anfrage und liefert die Antwort.
#[cfg(test)]
pub(crate) fn send_test_request(port: u16, target: &str) -> String {
    let mut stream = match TcpStream::connect(("127.0.0.1", port)) {
        Ok(stream) => stream,
        Err(_) => return String::new(),
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let request = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(request.as_bytes());
    let _ = stream.flush();

    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;

    fn port_of(server: &LoopbackServer) -> u16 {
        url::Url::parse(&server.redirect_uri())
            .unwrap()
            .port()
            .unwrap()
    }

    fn wait_in_thread(
        expected_state: &'static str,
        limit: Duration,
    ) -> (mpsc::Receiver<AppResult<String>>, u16) {
        let server = LoopbackServer::bind().unwrap();
        let port = port_of(&server);
        let (sender, receiver) = mpsc::channel();

        thread::spawn(move || {
            let result = server.wait_for_code(expected_state, limit);
            let _ = sender.send(result);
        });

        (receiver, port)
    }

    #[test]
    fn accepts_matching_state_and_returns_code() {
        let (receiver, port) = wait_in_thread("state-123", Duration::from_secs(3));

        let response = send_test_request(port, "/oauth2/callback?code=abc&state=state-123");
        assert!(response.starts_with("HTTP/1.1 200"));

        assert_eq!(receiver.recv().unwrap().unwrap(), "abc");
    }

    #[test]
    fn rejects_wrong_state() {
        let (receiver, port) = wait_in_thread("state-123", Duration::from_secs(3));

        let response = send_test_request(port, "/oauth2/callback?code=abc&state=state-999");
        assert!(response.starts_with("HTTP/1.1 400"));

        let error = receiver.recv().unwrap().unwrap_err();
        assert!(error.is("state_mismatch"));
    }

    #[test]
    fn rejects_missing_state() {
        let (receiver, port) = wait_in_thread("state-123", Duration::from_secs(3));

        send_test_request(port, "/oauth2/callback?code=abc");
        let error = receiver.recv().unwrap().unwrap_err();
        assert!(error.is("state_mismatch"));
    }

    #[test]
    fn reports_denied_consent() {
        let (receiver, port) = wait_in_thread("state-123", Duration::from_secs(3));

        send_test_request(port, "/oauth2/callback?error=access_denied&state=state-123");
        let error = receiver.recv().unwrap().unwrap_err();
        assert!(error.is("consent_denied"));
    }

    #[test]
    fn ignores_unrelated_paths_and_waits() {
        let (receiver, port) = wait_in_thread("state-123", Duration::from_secs(3));

        let favicon = send_test_request(port, "/favicon.ico");
        assert!(favicon.starts_with("HTTP/1.1 404"));

        send_test_request(port, "/oauth2/callback?code=abc&state=state-123");
        assert_eq!(receiver.recv().unwrap().unwrap(), "abc");
    }

    #[test]
    fn rejects_missing_code() {
        let (receiver, port) = wait_in_thread("state-123", Duration::from_secs(3));

        send_test_request(port, "/oauth2/callback?state=state-123");
        let error = receiver.recv().unwrap().unwrap_err();
        assert!(error.is("invalid_response"));
    }

    #[test]
    fn times_out_without_callback() {
        let (receiver, _port) = wait_in_thread("state-123", Duration::from_millis(150));

        let error = receiver.recv().unwrap().unwrap_err();
        assert!(error.is("timeout"));
    }

    #[test]
    fn cancel_ends_the_wait_early() {
        let server = LoopbackServer::bind().unwrap();
        let flag = std::sync::Arc::new(AtomicBool::new(false));
        let trigger = std::sync::Arc::clone(&flag);

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            trigger.store(true, Ordering::Relaxed);
        });

        let started = Instant::now();
        let error = server
            .wait_for_code_cancellable("state-123", Duration::from_secs(5), Some(&flag))
            .unwrap_err();

        assert!(error.is("cancelled"));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn redirect_uri_uses_loopback_and_dynamic_port() {
        let first = LoopbackServer::bind().unwrap();
        let second = LoopbackServer::bind().unwrap();

        assert!(first.redirect_uri().starts_with("http://127.0.0.1:"));
        assert!(first.redirect_uri().ends_with(CALLBACK_PATH));
        assert_ne!(port_of(&first), 0);
        assert_ne!(first.redirect_uri(), second.redirect_uri());
    }

    #[test]
    fn validates_target_without_server() {
        assert_eq!(
            validate_callback("/oauth2/callback?code=x&state=s", "s").unwrap(),
            "x"
        );
        assert!(validate_callback("/other?code=x&state=s", "s").is_err());
        assert!(validate_callback("/oauth2/callback?code=x&state=s", "t").is_err());
    }

    #[test]
    fn validates_android_redirect_url() {
        let scheme = "com.googleusercontent.apps.123-abc";
        let url = "com.googleusercontent.apps.123-abc:/oauth2redirect?code=xyz&state=s1";

        assert_eq!(validate_redirect_url(url, scheme, "s1").unwrap(), "xyz");
        assert!(validate_redirect_url(url, "com.example.other", "s1").is_err());
        assert!(validate_redirect_url(url, scheme, "s2").is_err());
        assert!(validate_redirect_url(
            "com.googleusercontent.apps.123-abc:/wrong?code=xyz&state=s1",
            scheme,
            "s1"
        )
        .is_err());
        let denied = "com.googleusercontent.apps.123-abc:/oauth2redirect?error=access_denied&state=s1";
        assert!(validate_redirect_url(denied, scheme, "s1")
            .unwrap_err()
            .is("consent_denied"));
        let missing = "com.googleusercontent.apps.123-abc:/oauth2redirect?state=s1";
        assert!(validate_redirect_url(missing, scheme, "s1").is_err());
    }
}
