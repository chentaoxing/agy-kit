// Minimal Chrome DevTools Protocol client over a loopback WebSocket.
// Identical wire format for Electron/Chromium and WebView2 — Antigravity is Electron 44, so the
// hub page (https://127.0.0.1:<dynamic>/) is a plain Chromium page target.
// HTTP for /json/list is hand-rolled (read to Content-Length); RPC uses tungstenite with a socket
// timeout so `akit doctor` never hangs on a wedged renderer.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

// Antigravity serves its UI from a dynamic local HTTPS port (host is always 127.0.0.1).
pub const DEFAULT_PAGE_HOST: &str = "127.0.0.1";

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

fn content_length(head: &str) -> Option<usize> {
    for line in head.lines() {
        let l = line.trim_end();
        if l.len() > 15 && l[..15].eq_ignore_ascii_case("content-length:") {
            return l[15..].trim().parse::<usize>().ok();
        }
    }
    None
}

fn http_get_json(port: u16, path: &str) -> Result<Value, String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: application/json\r\n\r\n",
        path, port
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    // The Chromium CDP server keeps the connection alive, so read to the declared Content-Length
    // (or a short timeout / EOF) rather than read_to_end, which would hang and drop the body.
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 65536];
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_sub(&buf, b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
                    if let Some(cl) = content_length(&head) {
                        if buf.len() >= pos + 4 + cl {
                            break;
                        }
                    }
                }
                if Instant::now() >= deadline {
                    break;
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                break
            }
            Err(_) => break,
        }
    }
    let split = find_sub(&buf, b"\r\n\r\n").ok_or("no HTTP header from CDP")?;
    serde_json::from_slice(&buf[split + 4..]).map_err(|e| e.to_string())
}

pub fn list_targets(port: u16) -> Vec<Value> {
    match http_get_json(port, "/json/list") {
        Ok(Value::Array(v)) => v,
        _ => Vec::new(),
    }
}

fn host_of(url: &str) -> String {
    match url.find("://") {
        Some(i) => {
            let rest = &url[i + 3..];
            let hostport = rest.split('/').next().unwrap_or("");
            // strip the dynamic port: Antigravity's hub origin is https://127.0.0.1:<changing>/
            hostport.rsplit_once(':').map(|(h, _)| h).unwrap_or(hostport).to_string()
        }
        None => url.to_string(),
    }
}

fn host_match(url: &str, want: &str) -> bool {
    if want == "*" {
        return true;
    }
    let host = host_of(url);
    host == want || host.ends_with(&format!(".{}", want))
}

/// page targets we are willing to inject into (type == page, has a WS url, and origin matches).
/// The `data:` loading splash and `plugin://` webviews fail the host match and are skipped.
pub fn page_targets(port: u16, want_host: &str) -> Vec<Value> {
    let want = if want_host.is_empty() { DEFAULT_PAGE_HOST } else { want_host };
    list_targets(port)
        .into_iter()
        .filter(|t| {
            t.get("type").and_then(|x| x.as_str()) == Some("page")
                && t.get("webSocketDebuggerUrl").and_then(|x| x.as_str()).is_some()
                && host_match(t.get("url").and_then(|x| x.as_str()).unwrap_or(""), want)
        })
        .collect()
}

pub struct Api {
    ws: WebSocket<TcpStream>,
    id: u64,
}

fn addr_from_ws_url(url: &str) -> Result<String, String> {
    let after = url.strip_prefix("ws://").or_else(|| url.strip_prefix("wss://")).ok_or("not a ws url")?;
    let hostport = after.split('/').next().unwrap_or(after);
    if hostport.contains(':') {
        Ok(hostport.to_string())
    } else {
        Ok(format!("{}:80", hostport))
    }
}

impl Api {
    pub fn open(url: &str) -> Result<Api, String> {
        let hostport = addr_from_ws_url(url)?;
        let sock = hostport
            .to_socket_addrs()
            .map_err(|e| e.to_string())?
            .next()
            .ok_or("no address")?;
        let stream = TcpStream::connect(sock).map_err(|e| e.to_string())?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
        let (ws, _resp) = tungstenite::client(url, stream).map_err(|e| e.to_string())?;
        Ok(Api { ws, id: 0 })
    }

    /// Send one command and wait for the reply with our id, discarding interleaved events.
    pub fn rpc(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let my = self.id;
        let msg = json!({ "id": my, "method": method, "params": params });
        self.ws.send(Message::Text(msg.to_string())).map_err(|e| e.to_string())?;
        loop {
            let m = self.ws.read().map_err(|e| e.to_string())?;
            if let Message::Text(t) = m {
                let v: Value = match serde_json::from_str(&t) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if v.get("id").and_then(|x| x.as_u64()) == Some(my) {
                    if let Some(err) = v.get("error") {
                        return Err(err.get("message").and_then(|x| x.as_str()).unwrap_or("cdp error").to_string());
                    }
                    return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                }
            } else if let Message::Close(_) = m {
                return Err("socket closed".to_string());
            }
        }
    }

    pub fn close(&mut self) {
        let _ = self.ws.close(None);
    }
}

/// Run `f` against every eligible page target; collect (url, Ok(result) | Err(msg)).
pub fn each_page<F, R>(port: u16, want_host: &str, mut f: F) -> Vec<(String, Result<R, String>)>
where
    F: FnMut(&mut Api) -> Result<R, String>,
{
    let mut out = Vec::new();
    for t in page_targets(port, want_host) {
        let url = t.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let wsurl = t.get("webSocketDebuggerUrl").and_then(|x| x.as_str()).unwrap_or("");
        match Api::open(wsurl) {
            Ok(mut api) => {
                let r = f(&mut api);
                api.close();
                out.push((url, r));
            }
            Err(e) => out.push((url, Err(e))),
        }
    }
    out
}
