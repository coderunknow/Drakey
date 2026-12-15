//! `drakey serve`: a browser page that types through the real engine.
//!
//! The server speaks only the HTTP/1.1 that one local page needs, using the
//! standard library. It listens on the loopback address unless told otherwise.
//! Three checks keep a web page from using it. The request's Host must be an
//! allowed name, which stops DNS rebinding. A POST must carry a header that a
//! cross-site page cannot send without a preflight this server never answers.
//! A POST's Origin, when the browser sends one, must be the server's own. The
//! typed text is never logged.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use drakey_core::{Engine, Method, Options, ToneStyle, UnicodeForm};

/// The largest request line and headers that are read.
const MAX_HEAD_BYTES: u64 = 8 * 1024;
/// The largest body, which is the text to type.
const MAX_BODY_BYTES: usize = 16 * 1024;
/// How long a connection may stay silent before it is dropped.
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// The header that the page sends with each POST.
const REQUEST_HEADER: &str = "x-drakey-request";
/// The route that types text.
const TYPE_PATH: &str = "/api/type";

const HTML: &str = "text/html; charset=utf-8";
const JAVASCRIPT: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const PLAIN: &str = "text/plain; charset=utf-8";

const INDEX_HTML: &str = include_str!("../web/index.html");
const APP_JS: &str = include_str!("../web/app.js");
const APP_CSS: &str = include_str!("../web/app.css");

/// The page may load only its own scripts and styles, and call only this server.
const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self'; \
style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// A request that passed the framing rules. Only what the routes use is kept.
#[derive(Debug)]
struct Request {
    method: String,
    target: String,
    host: Option<String>,
    origin: Option<String>,
    drakey_header: bool,
    body: Vec<u8>,
}

/// The answer to write back.
#[derive(Debug)]
struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

/// Reads one request. An error is the status code to answer with.
fn read_request(stream: impl Read) -> Result<Request, u16> {
    let mut reader = BufReader::new(stream.take(MAX_HEAD_BYTES));
    let mut line = String::new();
    read_line(&mut reader, &mut line)?;
    let request_line = line.strip_suffix("\r\n").ok_or(400u16)?;
    let fields: Vec<&str> = request_line.split(' ').collect();
    let (method, target) = match fields.as_slice() {
        [method, target, version] if *version == "HTTP/1.1" => {
            (method.to_string(), target.to_string())
        }
        _ => return Err(400),
    };
    let mut host = None;
    let mut origin = None;
    let mut origin_seen = false;
    let mut drakey_header = false;
    let mut length: usize = 0;
    let mut length_seen = false;
    loop {
        line.clear();
        if read_line(&mut reader, &mut line)? == 0 {
            // The head ended before its blank line, or ran past its limit.
            return Err(400);
        }
        let text = line.strip_suffix("\r\n").ok_or(400u16)?;
        if text.is_empty() {
            break;
        }
        let (name, value) = text.split_once(':').ok_or(400u16)?;
        if !valid_header_name(name) {
            return Err(400);
        }
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "host" if host.is_none() => host = Some(value.to_string()),
            "host" => return Err(400),
            "origin" if !origin_seen => {
                origin = Some(value.to_string());
                origin_seen = true;
            }
            "origin" => return Err(400),
            REQUEST_HEADER => drakey_header = true,
            // Two lengths, even when equal, are ambiguous about the body.
            "content-length" if length_seen => return Err(400),
            "content-length" => {
                if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(400);
                }
                length = value.parse().map_err(|_| 400u16)?;
                length_seen = true;
            }
            "transfer-encoding" => return Err(501),
            _ => {}
        }
    }
    if length > MAX_BODY_BYTES {
        return Err(413);
    }
    // The body has its own budget: the head's limit is already spent or partly spent.
    reader
        .get_mut()
        .set_limit(u64::try_from(length).unwrap_or(u64::MAX));
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).map_err(|_| 400u16)?;
    Ok(Request {
        method,
        target,
        host,
        origin,
        drakey_header,
        body,
    })
}

fn read_line(reader: &mut impl BufRead, line: &mut String) -> Result<usize, u16> {
    let bytes = reader.read_line(line).map_err(|_| 400u16)?;
    if bytes != 0 {
        let Some(content) = line.strip_suffix("\r\n") else {
            return Err(400);
        };
        if content.contains(['\r', '\n']) {
            return Err(400);
        }
    }
    Ok(bytes)
}

/// Whether a header field name uses only the HTTP token characters.
fn valid_header_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

/// The answer to one request, given the host names this server accepts.
fn respond(request: &Request, allowed: &[String]) -> Response {
    let Some(authority) = request.host.as_deref() else {
        return failure(400);
    };
    if !host_allowed(authority, allowed) {
        return failure(403);
    }
    let (path, query) = request
        .target
        .split_once('?')
        .unwrap_or((request.target.as_str(), ""));
    match (request.method.as_str(), path) {
        ("GET", "/") => reply(200, HTML, INDEX_HTML),
        ("GET", "/app.js") => reply(200, JAVASCRIPT, APP_JS),
        ("GET", "/app.css") => reply(200, CSS, APP_CSS),
        ("POST", TYPE_PATH) => type_text(request, authority, query),
        (_, "/" | "/app.js" | "/app.css" | TYPE_PATH) => failure(405),
        _ => failure(404),
    }
}

/// Types the body with the options named in the query, one word per line.
fn type_text(request: &Request, authority: &str, query: &str) -> Response {
    // A cross-site page fails the first check: it cannot send the custom
    // header without a preflight. An Origin that is not ours fails the second.
    if !request.drakey_header {
        return failure(403);
    }
    if let Some(origin) = request.origin.as_deref() {
        if !origin.eq_ignore_ascii_case(&format!("http://{authority}")) {
            return failure(403);
        }
    }
    let Ok(options) = options_from_query(query) else {
        return failure(400);
    };
    let Ok(keys) = std::str::from_utf8(&request.body) else {
        return failure(400);
    };
    let mut engine = Engine::new(options);
    let lines = crate::type_lines(&mut engine, keys);
    reply(200, PLAIN, &lines.join("\n"))
}

/// Reads the engine options from the query. An unknown name or value is
/// refused, so a typo is an error and not a silent default.
fn options_from_query(query: &str) -> Result<Options, &'static str> {
    let mut options = Options::default();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        match name {
            "method" => options.method = Method::parse(value).ok_or("method")?,
            "tone" => options.tone_style = ToneStyle::parse(value).ok_or("tone")?,
            "form" => options.unicode = UnicodeForm::parse(value).ok_or("form")?,
            _ => return Err("query"),
        }
    }
    Ok(options)
}

/// Whether the Host header names one of the allowed hosts. A port is optional,
/// but if present it must be a valid decimal port. IPv6 literals must be
/// bracketed and parse as IPv6; malformed authorities are never normalized
/// into an allowed host.
fn host_allowed(authority: &str, allowed: &[String]) -> bool {
    if let Some(bracketed) = authority.strip_prefix('[') {
        let Some((address, suffix)) = bracketed.split_once(']') else {
            return false;
        };
        let port = if suffix.is_empty() {
            None
        } else {
            let Some(port) = suffix.strip_prefix(':') else {
                return false;
            };
            Some(port)
        };
        if !valid_port(port) {
            return false;
        }
        let Ok(address) = address.parse::<std::net::Ipv6Addr>() else {
            return false;
        };
        return allowed.iter().any(|candidate| {
            candidate
                .parse::<std::net::Ipv6Addr>()
                .is_ok_and(|candidate| candidate == address)
        });
    }

    // An unbracketed colon is either one host/port separator or a malformed
    // IPv6 authority. Multiple colons are not accepted here.
    let (name, port) = match authority.split_once(':') {
        Some((name, port)) if !port.contains(':') => (name, Some(port)),
        Some(_) => return false,
        None => (authority, None),
    };
    if name.is_empty() || !valid_port(port) {
        return false;
    }
    allowed
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(name))
}

/// Reject empty, non-decimal and out-of-range ports.
fn valid_port(port: Option<&str>) -> bool {
    match port {
        None => true,
        Some(port) => {
            !port.is_empty()
                && port.bytes().all(|byte| byte.is_ascii_digit())
                && port.parse::<u16>().is_ok()
        }
    }
}

fn reply(status: u16, content_type: &'static str, body: &str) -> Response {
    Response {
        status,
        content_type,
        body: body.as_bytes().to_vec(),
    }
}

fn failure(status: u16) -> Response {
    reply(status, PLAIN, reason(status))
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        501 => "Not Implemented",
        _ => "Internal Server Error",
    }
}

fn write_response(stream: &mut impl Write, response: &Response) -> std::io::Result<()> {
    let status = reason(response.status);
    write!(stream, "HTTP/1.1 {} {status}\r\n", response.status)?;
    write!(stream, "Content-Type: {}\r\n", response.content_type)?;
    let length = response.body.len();
    write!(stream, "Content-Length: {length}\r\n")?;
    write!(
        stream,
        "Content-Security-Policy: {CONTENT_SECURITY_POLICY}\r\n"
    )?;
    stream.write_all(b"Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n")?;
    stream.write_all(b"Referrer-Policy: no-referrer\r\nConnection: close\r\n\r\n")?;
    stream.write_all(&response.body)?;
    stream.flush()
}

/// Accepts one connection and answers its request. A connection that fails
/// is dropped without a reply and without a log line, so its text stays
/// private. An error is returned only when accepting fails.
pub fn serve_one(listener: &TcpListener, allowed: &[String]) -> std::io::Result<()> {
    let (mut stream, _) = listener.accept()?;
    let _ = answer(&mut stream, allowed);
    Ok(())
}

fn answer(stream: &mut TcpStream, allowed: &[String]) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let response = match read_request(&*stream) {
        Ok(request) => respond(&request, allowed),
        Err(status) => failure(status),
    };
    write_response(stream, &response)
}

/// Serves connections until the process stops.
///
/// A failed accept (a connection aborted before it was taken, or a full table
/// of open files) does not end the playground: the next connection is still
/// served, after a short pause that keeps a persistent failure from spinning.
pub fn serve(listener: &TcpListener, allowed: &[String]) -> std::io::Result<()> {
    loop {
        if serve_one(listener, allowed).is_err() {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{read_request, respond, serve_one, write_response, Request, TYPE_PATH};
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    fn allowed() -> Vec<String> {
        ["localhost", "127.0.0.1", "::1"]
            .iter()
            .map(|name| name.to_string())
            .collect()
    }

    fn request(text: &str) -> Request {
        read_request(text.as_bytes()).expect("a well-formed request")
    }

    /// A POST to `target` with the page's header, `extra` headers, and `body`.
    fn post(target: &str, extra: &str, body: &str) -> String {
        format!(
            "POST {target} HTTP/1.1\r\nHost: localhost:7878\r\nX-Drakey-Request: 1\r\n\
             {extra}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn two_content_lengths_are_refused_even_when_equal() {
        let text = "POST /api/type HTTP/1.1\r\nHost: localhost\r\n\
                    Content-Length: 1\r\nContent-Length: 1\r\n\r\nx";
        assert_eq!(read_request(text.as_bytes()).err(), Some(400));
    }

    #[test]
    fn duplicate_origin_headers_are_refused() {
        let text = post(
            TYPE_PATH,
            "Origin: http://evil.example\r\nOrigin: http://localhost:7878\r\n",
            "a",
        );
        assert_eq!(read_request(text.as_bytes()).err(), Some(400));
    }

    #[test]
    fn malformed_header_names_and_content_lengths_are_refused() {
        for text in [
            "GET / HTTP/1.1\r\n Host: localhost\r\n\r\n",
            "GET / HTTP/1.1\r\nHost : localhost\r\n\r\n",
            "POST /api/type HTTP/1.1\r\nHost: localhost\r\nContent-Length: +1\r\n\r\na",
        ] {
            assert_eq!(read_request(text.as_bytes()).err(), Some(400), "{text:?}");
        }
    }

    #[test]
    fn request_lines_require_crlf_and_exact_spacing() {
        let lf_only = "GET / HTTP/1.1\nHost: localhost\n\n";
        let trailing_space = "GET / HTTP/1.1 \r\nHost: localhost\r\n\r\n";
        let missing_terminator = "GET / HTTP/1.1\r";
        let embedded_cr = "GET / HTTP/1.1\r\r\nHost: localhost\r\n\r\n";
        for text in [lf_only, trailing_space, missing_terminator, embedded_cr] {
            assert_eq!(read_request(text.as_bytes()).err(), Some(400), "{text:?}");
        }
    }

    #[test]
    fn the_page_is_served_under_a_strict_policy() {
        let get = "GET / HTTP/1.1\r\nHost: localhost:7878\r\n\r\n";
        let response = respond(&request(get), &allowed());
        assert_eq!(response.status, 200);
        assert!(response.body.starts_with(b"<!doctype html>"));
        let mut wire = Vec::new();
        write_response(&mut wire, &response).expect("write");
        let wire = String::from_utf8_lossy(&wire).into_owned();
        assert!(wire.contains("Content-Security-Policy: default-src 'none'; script-src 'self'"));
        assert!(wire.contains("X-Content-Type-Options: nosniff"));
    }

    #[test]
    fn the_engine_types_what_the_page_sends() {
        let target = format!("{TYPE_PATH}?method=telex&tone=old&form=nfc");
        let response = respond(&request(&post(&target, "", "vieejt\naa")), &allowed());
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "việt\nâ".as_bytes());
    }

    #[test]
    fn a_cross_site_or_scripted_post_is_refused() {
        let without_header = format!(
            "POST {TYPE_PATH} HTTP/1.1\r\nHost: localhost:7878\r\nContent-Length: 1\r\n\r\na"
        );
        let refused = respond(&request(&without_header), &allowed());
        assert_eq!(refused.status, 403);
        let foreign = post(TYPE_PATH, "Origin: http://evil.example\r\n", "a");
        assert_eq!(respond(&request(&foreign), &allowed()).status, 403);
        let own = post(TYPE_PATH, "Origin: http://localhost:7878\r\n", "a");
        assert_eq!(respond(&request(&own), &allowed()).status, 200);
    }

    #[test]
    fn a_host_that_is_not_allowed_is_refused() {
        let rebound = "GET / HTTP/1.1\r\nHost: evil.example:7878\r\n\r\n";
        assert_eq!(respond(&request(rebound), &allowed()).status, 403);
        let ipv6 = "GET / HTTP/1.1\r\nHost: [::1]:7878\r\n\r\n";
        assert_eq!(respond(&request(ipv6), &allowed()).status, 200);
        let expanded_ipv6 = "GET / HTTP/1.1\r\nHost: [0:0:0:0:0:0:0:1]:7878\r\n\r\n";
        assert_eq!(respond(&request(expanded_ipv6), &allowed()).status, 200);
        let no_host = "GET / HTTP/1.1\r\n\r\n";
        assert_eq!(respond(&request(no_host), &allowed()).status, 400);
    }

    #[test]
    fn malformed_host_authorities_do_not_match_an_allowed_host() {
        for authority in [
            "[::1]suffix",
            "[::1]:not-a-port",
            "[::1]:65536",
            "localhost:",
            "localhost:+80",
            "localhost:not-a-port",
            "::1",
        ] {
            let text = format!("GET / HTTP/1.1\r\nHost: {authority}\r\n\r\n");
            assert_eq!(
                respond(&request(&text), &allowed()).status,
                403,
                "authority {authority:?} must be rejected"
            );
        }
    }

    #[test]
    fn an_unknown_option_is_a_bad_request() {
        for query in ["method=nope", "tone=sideways", "form=utf16", "colour=red"] {
            let target = format!("{TYPE_PATH}?{query}");
            let response = respond(&request(&post(&target, "", "a")), &allowed());
            assert_eq!(response.status, 400, "{query}");
        }
    }

    #[test]
    fn a_wrong_method_or_an_unknown_path_is_refused() {
        let put = "PUT / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert_eq!(respond(&request(put), &allowed()).status, 405);
        let missing = "GET /nope HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert_eq!(respond(&request(missing), &allowed()).status, 404);
        let get_type = format!("GET {TYPE_PATH} HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(respond(&request(&get_type), &allowed()).status, 405);
    }

    #[test]
    fn a_bad_framing_is_refused_while_it_is_read() {
        let big = format!(
            "POST {TYPE_PATH} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 20000\r\n\r\n"
        );
        assert_eq!(read_request(big.as_bytes()).err(), Some(413));
        let chunked =
            "POST /api/type HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n";
        assert_eq!(read_request(chunked.as_bytes()).err(), Some(501));
        let truncated = "POST /api/type HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\n\r\nab";
        assert_eq!(read_request(truncated.as_bytes()).err(), Some(400));
        let not_http = "hello\r\n\r\n";
        assert_eq!(read_request(not_http.as_bytes()).err(), Some(400));
        let endless = format!("GET / HTTP/1.1\r\nX-Pad: {}\r\n\r\n", "a".repeat(9000));
        assert_eq!(read_request(endless.as_bytes()).err(), Some(400));
    }

    #[test]
    fn a_real_connection_gets_the_page() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("address");
        let server = std::thread::spawn(move || serve_one(&listener, &allowed()));
        let mut client = TcpStream::connect(address).expect("connect");
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        client
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .expect("write");
        let mut reply = String::new();
        client.read_to_string(&mut reply).expect("read");
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        server.join().expect("server thread").expect("accept");
    }
}
