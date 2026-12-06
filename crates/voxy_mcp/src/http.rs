//! Loopback-only MCP `2025-06-18` Streamable HTTP + SSE transport (`std::net::TcpListener`).

use crate::context::{NotificationScope, OutboundSink};
use crate::router::{DispatchOutcome, McpHandler, Router};
use crate::types::{INVALID_REQUEST, PARSE_ERROR, SUPPORTED_PROTOCOL_VERSIONS, jsonrpc_error};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_HISTORY_EVENTS: usize = 256;
/// Upper bound on concurrently served sockets; each one owns a thread.
const MAX_CONNECTIONS: usize = 64;
/// Upper bound on live sessions; `initialize` beyond it is refused.
const MAX_SESSIONS: usize = 32;
/// Upper bound on concurrent GET event streams per session; each one owns a thread.
const MAX_SUBSCRIBERS: usize = 8;

#[derive(Clone, Debug)]
struct SseEvent {
    id: u64,
    data: String,
}

enum PostStreamMsg {
    Event(SseEvent),
    Finish(Option<Value>),
}

#[derive(Debug)]
struct SseSubscriber {
    id: u64,
    tx: mpsc::Sender<SseEvent>,
}

#[derive(Debug)]
struct HttpSession<H> {
    id: String,
    router: Arc<Router<H>>,
    terminated: AtomicBool,
    /// Value of the server-wide use counter at the last lookup; the smallest
    /// one marks the least recently used session.
    last_used: AtomicU64,
    event_seq: AtomicU64,
    subscriber_seq: AtomicU64,
    history: Mutex<VecDeque<SseEvent>>,
    subscribers: Mutex<Vec<SseSubscriber>>,
    pending_client: Mutex<HashMap<String, mpsc::Sender<Value>>>,
}

impl<H: McpHandler> HttpSession<H> {
    fn new(id: String, handler: Arc<H>, last_used: u64) -> Self {
        Self {
            id,
            router: Arc::new(Router::new(handler)),
            terminated: AtomicBool::new(false),
            last_used: AtomicU64::new(last_used),
            event_seq: AtomicU64::new(0),
            subscriber_seq: AtomicU64::new(0),
            history: Mutex::new(VecDeque::with_capacity(MAX_HISTORY_EVENTS)),
            subscribers: Mutex::new(Vec::new()),
            pending_client: Mutex::new(HashMap::new()),
        }
    }

    fn record_and_broadcast(&self, value: &Value) -> SseEvent {
        let id = self.event_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let data = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned());
        let event = SseEvent { id, data };
        // Keep the history lock across the subscriber fan-out. `register_subscriber`
        // snapshots history and subscribes under the same lock in the same order, so a
        // reconnecting client cannot receive one event both in its replay snapshot and
        // live. A poisoned history lock still fans out below the retained guard.
        let mut history = match self.history.lock() {
            Ok(history) => history,
            Err(poisoned) => poisoned.into_inner(),
        };
        if history.len() >= MAX_HISTORY_EVENTS {
            history.pop_front();
        }
        history.push_back(event.clone());
        if let Ok(mut subs) = self.subscribers.lock() {
            subs.retain(|sub| sub.tx.send(event.clone()).is_ok());
        }
        event
    }

    fn has_live_get_subscriber(&self) -> bool {
        self.subscribers.lock().is_ok_and(|subs| !subs.is_empty())
    }

    fn register_subscriber(
        self: &Arc<Self>,
        last_event_id: Option<u64>,
    ) -> Option<(Vec<SseEvent>, mpsc::Receiver<SseEvent>, SubscriberGuard<H>)> {
        let (tx, rx) = mpsc::channel();
        let sub_id = self.subscriber_seq.fetch_add(1, Ordering::Relaxed) + 1;
        // Hold the history lock while registering the subscriber so a broadcast
        // cannot slip between the replay snapshot and the subscription. Lock
        // order matches `record_and_broadcast`: history first, then subscribers.
        let history = self.history.lock();
        let replay = history
            .as_ref()
            .map(|history| {
                history
                    .iter()
                    .filter(|ev| last_event_id.is_some_and(|after| ev.id > after))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        {
            let mut subs = self.subscribers.lock().ok()?;
            if subs.len() >= MAX_SUBSCRIBERS {
                return None;
            }
            subs.push(SseSubscriber { id: sub_id, tx });
        }
        drop(history);
        Some((
            replay,
            rx,
            SubscriberGuard {
                session: Arc::clone(self),
                sub_id,
            },
        ))
    }

    fn deliver_client_response(&self, msg: Value) {
        let Some(id) = msg.get("id") else {
            return;
        };
        if let Ok(mut pending) = self.pending_client.lock()
            && let Some(tx) = pending.remove(&id.to_string())
        {
            let _ = tx.send(msg);
        }
    }
}

struct SubscriberGuard<H: McpHandler> {
    session: Arc<HttpSession<H>>,
    sub_id: u64,
}

impl<H: McpHandler> Drop for SubscriberGuard<H> {
    fn drop(&mut self) {
        if let Ok(mut subs) = self.session.subscribers.lock() {
            subs.retain(|sub| sub.id != self.sub_id);
        }
    }
}

struct PostSink<H: McpHandler> {
    session: Arc<HttpSession<H>>,
    accepts_sse: bool,
    stream_tx: Mutex<Option<mpsc::Sender<PostStreamMsg>>>,
}

impl<H: McpHandler> PostSink<H> {
    fn new(
        session: Arc<HttpSession<H>>,
        accepts_sse: bool,
        stream_tx: Option<mpsc::Sender<PostStreamMsg>>,
    ) -> Self {
        Self {
            session,
            accepts_sse,
            stream_tx: Mutex::new(stream_tx),
        }
    }

    fn send_post_event(&self, event: SseEvent) -> bool {
        if !self.accepts_sse {
            return false;
        }
        let Ok(mut guard) = self.stream_tx.lock() else {
            return false;
        };
        if let Some(tx) = guard.as_ref() {
            if tx.send(PostStreamMsg::Event(event)).is_ok() {
                return true;
            }
            *guard = None;
        }
        false
    }
}

impl<H: McpHandler> OutboundSink for PostSink<H> {
    fn emit_notification(&self, scope: NotificationScope, method: &str, params: Value) {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let event = self.session.record_and_broadcast(&payload);
        if scope == NotificationScope::Request {
            let _ = self.send_post_event(event);
        }
    }

    fn send_client_request(
        &self,
        id: Value,
        method: &str,
        params: Value,
    ) -> Result<mpsc::Receiver<Value>, String> {
        let key = id.to_string();
        let (tx, rx) = mpsc::channel();
        {
            let mut guard = self
                .session
                .pending_client
                .lock()
                .map_err(|_| "session client registry poisoned".to_owned())?;
            guard.insert(key, tx);
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let event = self.session.record_and_broadcast(&payload);
        if !self.session.has_live_get_subscriber() {
            let _ = self.send_post_event(event);
        }
        Ok(rx)
    }

    fn abandon_client_request(&self, id: &Value) {
        if let Ok(mut guard) = self.session.pending_client.lock() {
            guard.remove(&id.to_string());
        }
    }
}

#[derive(Debug)]
struct ServerState<H> {
    handler: Arc<H>,
    sessions: Mutex<HashMap<String, Arc<HttpSession<H>>>>,
    session_seq: AtomicU64,
    use_seq: AtomicU64,
    shutdown: AtomicBool,
    connections: AtomicUsize,
}

impl<H: McpHandler> ServerState<H> {
    fn next_use(&self) -> u64 {
        self.use_seq.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Registers a new session. At the cap, the least recently used session
    /// that nothing is working on is closed to make room: clients that vanish
    /// without a DELETE would otherwise pin their slots until restart. Returns
    /// `None` only when every session has a request or stream in progress.
    fn create_session(&self) -> Option<Arc<HttpSession<H>>> {
        use std::hash::{BuildHasher, Hasher};
        let seq = self.session_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let entropy = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        let seed = format!(
            "voxy-mcp:{}:{seq}:{nanos}:{entropy:016x}",
            std::process::id()
        );
        let session_id = blake3::hash(seed.as_bytes()).to_hex()[..32].to_owned();
        let mut guard = self.sessions.lock().ok()?;
        if guard.len() >= MAX_SESSIONS {
            // Lookups clone the `Arc` under this lock, so a count of one means
            // no request handler or event stream holds the session.
            let idle = guard
                .values()
                .filter(|s| Arc::strong_count(s) == 1)
                .min_by_key(|s| s.last_used.load(Ordering::Relaxed))
                .map(|s| s.id.clone())?;
            if let Some(evicted) = guard.remove(&idle) {
                evicted.terminated.store(true, Ordering::Release);
            }
        }
        let session = Arc::new(HttpSession::new(
            session_id.clone(),
            Arc::clone(&self.handler),
            self.next_use(),
        ));
        guard.insert(session_id, Arc::clone(&session));
        Some(session)
    }

    fn get_session(&self, id: &str) -> Option<Arc<HttpSession<H>>> {
        let guard = self.sessions.lock().ok()?;
        let session = guard
            .get(id)
            .filter(|s| !s.terminated.load(Ordering::Acquire))?;
        session.last_used.store(self.next_use(), Ordering::Relaxed);
        Some(Arc::clone(session))
    }

    fn delete_session(&self, id: &str) -> bool {
        let removed = self
            .sessions
            .lock()
            .ok()
            .and_then(|mut guard| guard.remove(id));
        if let Some(session) = removed {
            session.terminated.store(true, Ordering::Release);
            if let Ok(mut subs) = session.subscribers.lock() {
                subs.clear();
            }
            true
        } else {
            false
        }
    }
}

#[derive(Debug)]
pub struct HttpServer<H: McpHandler> {
    addr: SocketAddr,
    state: Arc<ServerState<H>>,
    join: Option<JoinHandle<()>>,
}

impl<H: McpHandler + 'static> HttpServer<H> {
    pub fn spawn(handler: Arc<H>, addr: SocketAddr) -> io::Result<Self> {
        if !addr.ip().is_loopback() {
            return Err(io::Error::new(
                io::ErrorKind::AddrNotAvailable,
                format!("Streamable HTTP MCP binds loopback only (refused {addr})"),
            ));
        }
        let listener = TcpListener::bind(addr)?;
        let bound = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        let state = Arc::new(ServerState {
            handler,
            sessions: Mutex::new(HashMap::new()),
            session_seq: AtomicU64::new(0),
            use_seq: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let loop_state = Arc::clone(&state);
        let join = thread::spawn(move || accept_loop(listener, loop_state));
        Ok(Self {
            addr: bound,
            state,
            join: Some(join),
        })
    }

    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn shutdown(&mut self) {
        self.state.shutdown.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }

    pub fn wait(mut self) {
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl<H: McpHandler> Drop for HttpServer<H> {
    fn drop(&mut self) {
        self.state.shutdown.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub fn serve_http<H: McpHandler + 'static>(handler: Arc<H>, addr: SocketAddr) -> io::Result<()> {
    let mut server = HttpServer::spawn(handler, addr)?;
    if let Some(join) = server.join.take() {
        let _ = join.join();
    }
    Ok(())
}

fn accept_loop<H: McpHandler + 'static>(listener: TcpListener, state: Arc<ServerState<H>>) {
    while !state.shutdown.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                if state.connections.fetch_add(1, Ordering::AcqRel) >= MAX_CONNECTIONS {
                    state.connections.fetch_sub(1, Ordering::AcqRel);
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                    let _ = write_simple_response(
                        &mut stream,
                        "503 Service Unavailable",
                        "text/plain",
                        b"too many connections",
                    );
                    continue;
                }
                let conn_state = Arc::clone(&state);
                thread::spawn(move || {
                    let guard_state = Arc::clone(&conn_state);
                    let _slot = ConnectionSlot(&guard_state.connections);
                    handle_connection(stream, conn_state);
                });
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
}

/// Releases a connection slot when the connection thread ends, panics included.
struct ConnectionSlot<'a>(&'a AtomicUsize);

impl Drop for ConnectionSlot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct ParsedRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn handle_connection<H: McpHandler + 'static>(mut stream: TcpStream, state: Arc<ServerState<H>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_nonblocking(false);
    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);
    let req = match read_http_request(&mut reader) {
        Ok(r) => r,
        Err((status, msg)) => {
            let _ = write_simple_response(&mut stream, status, "application/json", msg.as_bytes());
            return;
        }
    };
    if let Some((status, msg)) = validate_common_headers(&req) {
        let _ = write_simple_response(&mut stream, status, "application/json", msg.as_bytes());
        return;
    }
    match req.method.as_str() {
        "POST" => handle_post(&req, &mut stream, &state),
        "GET" => handle_get(&req, &mut stream, &state),
        "DELETE" => handle_delete(&req, &mut stream, &state),
        _ => {
            let _ = write_simple_response(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain; charset=utf-8",
                b"Method not allowed",
            );
        }
    }
}

/// A `SO_RCVTIMEO` expiry on a blocking socket surfaces as `WouldBlock`, not `TimedOut`, so both
/// kinds mean the client stopped feeding the request in time. The connection handler only ever
/// hands this path blocking readers, which is what makes the mapping sound.
fn is_timeout(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}

/// Fills `buf` before `deadline`. `read_exact` restarts the socket timeout on every byte, so a
/// client dripping one byte per timeout is only bounded by a deadline checked inside the loop.
/// The check runs before each blocking read, so one stalled read can still overrun by a single
/// socket timeout: the bound is the deadline plus `SO_RCVTIMEO`, not the deadline alone.
fn fill_before_deadline<R: BufRead>(
    reader: &mut R,
    buf: &mut [u8],
    deadline: std::time::Instant,
    timeout_msg: &'static str,
    truncated_msg: &'static str,
) -> Result<(), (&'static str, String)> {
    let timeout = || {
        (
            "408 Request Timeout",
            format!(r#"{{"error":"{timeout_msg}"}}"#),
        )
    };
    let truncated = || {
        (
            "400 Bad Request",
            format!(r#"{{"error":"{truncated_msg}"}}"#),
        )
    };
    let mut filled = 0usize;
    while filled < buf.len() {
        if std::time::Instant::now() > deadline {
            return Err(timeout());
        }
        let want = (buf.len() - filled).min(64 * 1024);
        match reader.read(&mut buf[filled..filled + want]) {
            Ok(n) if n > 0 => filled += n,
            Ok(_) => return Err(truncated()),
            Err(ref err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(ref err) if is_timeout(err) => return Err(timeout()),
            Err(_) => return Err(truncated()),
        }
    }
    Ok(())
}

fn read_bounded_utf8_line<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
    err_msg: &'static str,
    deadline: std::time::Instant,
) -> Result<(usize, String), (&'static str, String)> {
    let mut raw = Vec::new();
    let n = crate::stdio::read_bounded_line_with_limit(reader, &mut raw, max_bytes, Some(deadline))
        .map_err(|err| {
            if is_timeout(&err) {
                (
                    "408 Request Timeout",
                    r#"{"error":"request timeout"}"#.to_owned(),
                )
            } else {
                ("400 Bad Request", format!(r#"{{"error":"{err_msg}"}}"#))
            }
        })?;
    if n == 0 || raw.len() > max_bytes {
        return Err(("400 Bad Request", format!(r#"{{"error":"{err_msg}"}}"#)));
    }
    let s = String::from_utf8(raw)
        .map_err(|_| ("400 Bad Request", format!(r#"{{"error":"{err_msg}"}}"#)))?;
    Ok((n, s))
}

fn read_http_request<R: BufRead>(reader: &mut R) -> Result<ParsedRequest, (&'static str, String)> {
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let (_, request_line) =
        read_bounded_utf8_line(reader, 8192, "empty or oversized request line", deadline)?;
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Err((
            "400 Bad Request",
            r#"{"error":"malformed HTTP request line"}"#.to_owned(),
        ));
    }
    let path = parts[1].split('?').next().unwrap_or(parts[1]).to_owned();
    let headers = read_headers(reader, deadline)?;
    let body = read_body(reader, &headers, deadline)?;
    Ok(ParsedRequest {
        method: parts[0].to_ascii_uppercase(),
        path,
        headers,
        body,
    })
}

fn read_headers<R: BufRead>(
    reader: &mut R,
    deadline: std::time::Instant,
) -> Result<HashMap<String, String>, (&'static str, String)> {
    let mut headers = HashMap::new();
    let mut bytes_read = 0usize;
    loop {
        if std::time::Instant::now() > deadline {
            return Err((
                "408 Request Timeout",
                r#"{"error":"request header timeout"}"#.to_owned(),
            ));
        }
        let rem = MAX_HEADER_BYTES.saturating_sub(bytes_read);
        if rem == 0 {
            return Err((
                "400 Bad Request",
                r#"{"error":"invalid headers"}"#.to_owned(),
            ));
        }
        let (n, line) = read_bounded_utf8_line(reader, rem, "invalid headers", deadline)?;
        bytes_read += n;
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            return Ok(headers);
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return Err((
                "400 Bad Request",
                r#"{"error":"malformed header"}"#.to_owned(),
            ));
        };
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
    }
}

fn read_body<R: BufRead>(
    reader: &mut R,
    headers: &HashMap<String, String>,
    deadline: std::time::Instant,
) -> Result<Vec<u8>, (&'static str, String)> {
    if std::time::Instant::now() > deadline {
        return Err((
            "408 Request Timeout",
            r#"{"error":"request body timeout"}"#.to_owned(),
        ));
    }
    if headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    {
        return read_chunked_body(reader, deadline);
    }
    let len = headers
        .get("content-length")
        .map_or(Ok(0usize), |v| v.parse::<usize>())
        .map_err(|_| {
            (
                "400 Bad Request",
                r#"{"error":"invalid Content-Length"}"#.to_owned(),
            )
        })?;
    if len > MAX_BODY_BYTES {
        return Err((
            "413 Payload Too Large",
            r#"{"error":"body exceeds 8 MiB"}"#.to_owned(),
        ));
    }
    let mut body = vec![0u8; len];
    fill_before_deadline(
        reader,
        &mut body,
        deadline,
        "request body timeout",
        "truncated request body",
    )?;
    Ok(body)
}

fn read_chunked_body<R: BufRead>(
    reader: &mut R,
    deadline: std::time::Instant,
) -> Result<Vec<u8>, (&'static str, String)> {
    let mut out = Vec::new();
    loop {
        if std::time::Instant::now() > deadline {
            return Err((
                "408 Request Timeout",
                r#"{"error":"chunked body timeout"}"#.to_owned(),
            ));
        }
        let (_, size_line) =
            read_bounded_utf8_line(reader, 1024, "invalid chunked body", deadline)?;
        let hex = size_line.trim().split(';').next().unwrap_or("");
        let size = usize::from_str_radix(hex, 16).map_err(|_| {
            (
                "400 Bad Request",
                r#"{"error":"invalid chunk size"}"#.to_owned(),
            )
        })?;
        if size == 0 {
            let mut tail = Vec::new();
            let _ =
                crate::stdio::read_bounded_line_with_limit(reader, &mut tail, 1024, Some(deadline));
            return Ok(out);
        }
        if out.len().saturating_add(size) > MAX_BODY_BYTES {
            return Err((
                "413 Payload Too Large",
                r#"{"error":"body exceeds 8 MiB"}"#.to_owned(),
            ));
        }
        let prev = out.len();
        out.resize(prev + size, 0);
        fill_before_deadline(
            reader,
            &mut out[prev..],
            deadline,
            "chunked body timeout",
            "truncated chunk",
        )?;
        let mut crlf = [0u8; 2];
        let _ = fill_before_deadline(
            reader,
            &mut crlf,
            deadline,
            "chunked body timeout",
            "truncated chunk",
        );
    }
}

fn validate_common_headers(req: &ParsedRequest) -> Option<(&'static str, String)> {
    if !matches!(req.path.as_str(), "/mcp" | "/mcp/" | "/") {
        return Some((
            "404 Not Found",
            r#"{"error":"endpoint not found"}"#.to_owned(),
        ));
    }
    if let Some(host) = req.headers.get("host")
        && !is_loopback_host_port(host)
    {
        return Some((
            "403 Forbidden",
            r#"{"error":"non-loopback Host rejected"}"#.to_owned(),
        ));
    }
    if let Some(origin) = req.headers.get("origin")
        && !is_loopback_origin(origin)
    {
        return Some((
            "403 Forbidden",
            r#"{"error":"non-loopback Origin rejected"}"#.to_owned(),
        ));
    }
    if let Some(version) = req.headers.get("mcp-protocol-version")
        && !SUPPORTED_PROTOCOL_VERSIONS.contains(&version.as_str())
    {
        return Some((
            "400 Bad Request",
            format!(r#"{{"error":"unsupported MCP-Protocol-Version: {version}"}}"#),
        ));
    }
    None
}

fn is_loopback_host_port(host_port: &str) -> bool {
    let trimmed = host_port.trim();
    if trimmed.is_empty() || trimmed.contains(['/', '?', '#', '@']) {
        return false;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((ipv6, port_part)) = rest.split_once(']') else {
            return false;
        };
        if !port_part.is_empty()
            && port_part
                .strip_prefix(':')
                .is_none_or(|p| p.parse::<u16>().is_err())
        {
            return false;
        }
        return ipv6
            .parse::<std::net::Ipv6Addr>()
            .is_ok_and(|ip| ip.is_loopback());
    }
    let host = match trimmed.split_once(':') {
        Some((h, port)) => {
            if port.parse::<u16>().is_err() {
                return false;
            }
            h
        }
        None => trimmed,
    };
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn is_loopback_origin(origin: &str) -> bool {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"));
    let Some(host_port) = rest else {
        return false;
    };
    is_loopback_host_port(host_port)
}

fn accept_flags(req: &ParsedRequest) -> (bool, bool, bool) {
    let Some(accept) = req.headers.get("accept") else {
        return (true, false, false);
    };
    let lower = accept.to_ascii_lowercase();
    let wildcard = lower.contains("*/*");
    let json = wildcard || lower.contains("application/json");
    let sse = wildcard || lower.contains("text/event-stream");
    let prefers_sse = lower.contains("text/event-stream")
        && (!lower.contains("application/json")
            || lower.find("text/event-stream") < lower.find("application/json"));
    (json, sse, prefers_sse)
}

fn require_session<H: McpHandler>(
    req: &ParsedRequest,
    state: &ServerState<H>,
) -> Result<Arc<HttpSession<H>>, (&'static str, String)> {
    let Some(id) = req.headers.get("mcp-session-id") else {
        return Err((
            "400 Bad Request",
            r#"{"error":"missing Mcp-Session-Id header"}"#.to_owned(),
        ));
    };
    state.get_session(id).ok_or_else(|| {
        (
            "404 Not Found",
            r#"{"error":"unknown or terminated MCP session"}"#.to_owned(),
        )
    })
}

fn parse_post_json(req: &ParsedRequest, stream: &mut TcpStream) -> Option<Value> {
    let msg: Value = match serde_json::from_slice(&req.body) {
        Ok(v) => v,
        Err(_) => {
            let err = jsonrpc_error(Value::Null, PARSE_ERROR, "Parse error: invalid JSON");
            let _ = write_json_response(stream, "400 Bad Request", None, &err);
            return None;
        }
    };
    if !msg.is_object() && msg.as_array().is_none_or(Vec::is_empty) {
        let err = jsonrpc_error(Value::Null, INVALID_REQUEST, "Invalid Request");
        let _ = write_json_response(stream, "400 Bad Request", None, &err);
        return None;
    }
    Some(msg)
}

fn handle_post<H: McpHandler + 'static>(
    req: &ParsedRequest,
    stream: &mut TcpStream,
    state: &Arc<ServerState<H>>,
) {
    let (accepts_json, accepts_sse, prefers_sse) = accept_flags(req);
    if !accepts_json && !accepts_sse {
        let _ = write_simple_response(
            stream,
            "406 Not Acceptable",
            "application/json",
            br#"{"error":"Accept must allow application/json or text/event-stream"}"#,
        );
        return;
    }
    let Some(msg) = parse_post_json(req, stream) else {
        return;
    };
    if let Some(batch) = msg.as_array() {
        handle_post_batch(req, stream, state, batch, accepts_sse, prefers_sse);
        return;
    }
    let obj = msg.as_object().expect("validated JSON object");
    if !obj.contains_key("method") && obj.contains_key("id") {
        match require_session(req, state) {
            Ok(session) => {
                session.deliver_client_response(msg);
                let _ = write_simple_response(stream, "202 Accepted", "application/json", b"");
            }
            Err((status, body)) => {
                let _ = write_simple_response(stream, status, "application/json", body.as_bytes());
            }
        }
        return;
    }
    if obj.get("method").and_then(Value::as_str) == Some("initialize") && obj.contains_key("id") {
        let Some(session) = state.create_session() else {
            let body = jsonrpc_error(
                obj.get("id").cloned().unwrap_or(Value::Null),
                INVALID_REQUEST,
                "too many busy sessions; retry later or DELETE one",
            );
            let _ = write_json_response(stream, "503 Service Unavailable", None, &body);
            return;
        };
        let sink: Arc<dyn OutboundSink> =
            Arc::new(PostSink::new(Arc::clone(&session), false, None));
        match session.router.dispatch(&msg, &sink) {
            DispatchOutcome::Reply(reply) => {
                let _ = write_json_response(stream, "200 OK", Some(&session.id), &reply);
            }
            DispatchOutcome::Cancelled | DispatchOutcome::None => {
                let _ = write_simple_response(stream, "202 Accepted", "application/json", b"");
            }
        }
        return;
    }
    let session = match require_session(req, state) {
        Ok(s) => s,
        Err((status, body)) => {
            let _ = write_simple_response(stream, status, "application/json", body.as_bytes());
            return;
        }
    };
    if !obj.contains_key("id") {
        let sink: Arc<dyn OutboundSink> =
            Arc::new(PostSink::new(Arc::clone(&session), false, None));
        let _ = session.router.dispatch(&msg, &sink);
        let _ = write_simple_response(stream, "202 Accepted", "application/json", b"");
        return;
    }
    dispatch_post_request(
        stream,
        session,
        msg,
        accepts_sse && prefers_sse,
        accepts_sse,
    );
}

fn handle_post_batch<H: McpHandler + 'static>(
    req: &ParsedRequest,
    stream: &mut TcpStream,
    state: &Arc<ServerState<H>>,
    batch: &[Value],
    accepts_sse: bool,
    prefers_sse: bool,
) {
    let session = match require_session(req, state) {
        Ok(s) => s,
        Err((status, body)) => {
            let _ = write_simple_response(stream, status, "application/json", body.as_bytes());
            return;
        }
    };
    let mut remainder = Vec::with_capacity(batch.len());
    let mut has_requests = false;
    for item in batch {
        if let Some(obj) = item.as_object() {
            if !obj.contains_key("method") && obj.contains_key("id") {
                session.deliver_client_response(item.clone());
                continue;
            }
            if obj.contains_key("id") {
                has_requests = true;
            }
        } else {
            has_requests = true;
        }
        remainder.push(item.clone());
    }
    if remainder.is_empty() {
        let _ = write_simple_response(stream, "202 Accepted", "application/json", b"");
        return;
    }
    let payload = Value::Array(remainder);
    if !has_requests {
        let sink: Arc<dyn OutboundSink> =
            Arc::new(PostSink::new(Arc::clone(&session), false, None));
        let _ = session.router.dispatch(&payload, &sink);
        let _ = write_simple_response(stream, "202 Accepted", "application/json", b"");
        return;
    }
    dispatch_post_request(
        stream,
        session,
        payload,
        accepts_sse && prefers_sse,
        accepts_sse,
    );
}

fn dispatch_post_request<H: McpHandler + 'static>(
    stream: &mut TcpStream,
    session: Arc<HttpSession<H>>,
    msg: Value,
    force_sse: bool,
    accepts_sse: bool,
) {
    let has_progress = msg
        .get("params")
        .and_then(|p| p.get("_meta"))
        .and_then(|m| m.get("progressToken"))
        .is_some();
    let immediate_sse = accepts_sse && (force_sse || has_progress);
    let (tx, rx) = mpsc::channel();
    let sink: Arc<dyn OutboundSink> = Arc::new(PostSink::new(
        Arc::clone(&session),
        accepts_sse,
        accepts_sse.then_some(tx.clone()),
    ));
    let request_id = msg.get("id").cloned().unwrap_or(Value::Null);
    let run_session = Arc::clone(&session);
    let worker = thread::spawn(move || {
        let reply = match run_session.router.dispatch(&msg, &sink) {
            DispatchOutcome::Reply(r) => Some(r),
            DispatchOutcome::Cancelled | DispatchOutcome::None => None,
        };
        let _ = tx.send(PostStreamMsg::Finish(reply));
    });

    let mut sse_started = false;
    let mut client_gone = false;
    if immediate_sse {
        if write_sse_headers(stream, Some(&session.id)).is_err() {
            session.router.cancel_request_id(&request_id);
            let _ = worker.join();
            return;
        }
        sse_started = true;
    }
    while let Ok(item) = rx.recv() {
        match item {
            PostStreamMsg::Event(ev) => {
                if !sse_started {
                    if write_sse_headers(stream, Some(&session.id)).is_err() {
                        client_gone = true;
                        break;
                    }
                    sse_started = true;
                }
                if write_sse_event(stream, &ev).is_err() {
                    client_gone = true;
                    break;
                }
            }
            PostStreamMsg::Finish(Some(reply)) => {
                if sse_started {
                    let ev = session.record_and_broadcast(&reply);
                    let _ = write_sse_event(stream, &ev);
                } else {
                    let _ = write_json_response(stream, "200 OK", Some(&session.id), &reply);
                }
                break;
            }
            PostStreamMsg::Finish(None) => {
                if !sse_started {
                    let _ = write_simple_response(stream, "202 Accepted", "application/json", b"");
                }
                break;
            }
        }
    }
    if client_gone {
        session.router.cancel_request_id(&request_id);
    }
    let _ = worker.join();
}

fn handle_get<H: McpHandler>(
    req: &ParsedRequest,
    stream: &mut TcpStream,
    state: &Arc<ServerState<H>>,
) {
    let (_, accepts_sse, _) = accept_flags(req);
    if !accepts_sse {
        let _ = write_simple_response(
            stream,
            "406 Not Acceptable",
            "application/json",
            br#"{"error":"GET requires Accept: text/event-stream"}"#,
        );
        return;
    }
    let session = match require_session(req, state) {
        Ok(s) => s,
        Err((status, body)) => {
            let _ = write_simple_response(stream, status, "application/json", body.as_bytes());
            return;
        }
    };
    let last_event_id = req
        .headers
        .get("last-event-id")
        .and_then(|v| v.parse::<u64>().ok());
    let Some((replay, rx, _guard)) = session.register_subscriber(last_event_id) else {
        let _ = write_simple_response(
            stream,
            "429 Too Many Requests",
            "application/json",
            br#"{"error":"too many event streams for this session"}"#,
        );
        return;
    };
    if write_sse_headers(stream, Some(&session.id)).is_err() {
        return;
    }
    for ev in replay {
        if write_sse_event(stream, &ev).is_err() {
            return;
        }
    }
    let _ = stream.write_all(b": connected\n\n");
    let _ = stream.flush();
    while !state.shutdown.load(Ordering::Acquire) && !session.terminated.load(Ordering::Acquire) {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(ev) => {
                if write_sse_event(stream, &ev).is_err() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if stream.write_all(b": keepalive\n\n").is_err() || stream.flush().is_err() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn handle_delete<H: McpHandler>(
    req: &ParsedRequest,
    stream: &mut TcpStream,
    state: &Arc<ServerState<H>>,
) {
    let Some(id) = req.headers.get("mcp-session-id") else {
        let _ = write_simple_response(
            stream,
            "400 Bad Request",
            "application/json",
            br#"{"error":"missing Mcp-Session-Id header"}"#,
        );
        return;
    };
    if state.delete_session(id) {
        let _ = write_simple_response(stream, "200 OK", "application/json", br#"{"closed":true}"#);
    } else {
        let _ = write_simple_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"error":"unknown session"}"#,
        );
    }
}

fn write_simple_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

fn write_json_response(
    stream: &mut TcpStream,
    status: &str,
    session_id: Option<&str>,
    body: &Value,
) -> io::Result<()> {
    let encoded = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        encoded.len()
    )?;
    if let Some(id) = session_id {
        write!(stream, "Mcp-Session-Id: {id}\r\n")?;
    }
    stream.write_all(b"\r\n")?;
    stream.write_all(&encoded)?;
    stream.flush()
}

fn write_sse_headers(stream: &mut TcpStream, session_id: Option<&str>) -> io::Result<()> {
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n",
    )?;
    if let Some(id) = session_id {
        write!(stream, "Mcp-Session-Id: {id}\r\n")?;
    }
    stream.write_all(b"\r\n")?;
    stream.flush()
}

fn write_sse_event(stream: &mut TcpStream, event: &SseEvent) -> io::Result<()> {
    write!(
        stream,
        "id: {}\nevent: message\ndata: {}\n\n",
        event.id, event.data
    )?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::{
        fill_before_deadline, read_body, read_bounded_utf8_line, read_chunked_body, read_headers,
    };
    use std::collections::HashMap;
    use std::io::{self, BufRead, BufReader, Read};
    use std::time::{Duration, Instant};

    /// Hands over one byte per call, which is what a client dripping below the socket
    /// read timeout looks like from the server side.
    struct Drip {
        data: &'static [u8],
        at: usize,
    }

    impl Read for Drip {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.at >= self.data.len() {
                return Ok(0);
            }
            buf[0] = self.data[self.at];
            self.at += 1;
            Ok(1)
        }
    }

    impl BufRead for Drip {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            Ok(&self.data[self.at..(self.at + 1).min(self.data.len())])
        }

        fn consume(&mut self, amt: usize) {
            self.at += amt;
        }
    }

    fn content_length(n: usize) -> HashMap<String, String> {
        let mut headers = HashMap::new();
        headers.insert("content-length".to_owned(), n.to_string());
        headers
    }

    /// A deadline the reader must treat as already passed, without sleeping to make one.
    fn expired() -> Instant {
        Instant::now()
            .checked_sub(Duration::from_millis(1))
            .expect("host uptime exceeds one millisecond")
    }

    #[test]
    fn an_expired_deadline_refuses_a_dripping_body() {
        let mut reader = BufReader::new(Drip {
            data: b"xxxxxxxxxxxxxxxx",
            at: 0,
        });
        let (status, _) = read_body(&mut reader, &content_length(8), expired())
            .expect_err("an expired deadline must stop the body read");
        assert_eq!(status, "408 Request Timeout");
    }

    #[test]
    fn a_dripping_body_inside_the_deadline_is_still_read() {
        let mut reader = BufReader::new(Drip {
            data: b"12345678",
            at: 0,
        });
        let later = Instant::now() + Duration::from_secs(30);
        assert_eq!(
            read_body(&mut reader, &content_length(8), later).unwrap(),
            b"12345678".to_vec()
        );
    }

    #[test]
    fn an_expired_deadline_refuses_a_header_without_a_line_feed() {
        let mut reader = BufReader::new(Drip {
            data: b"Host: 127.0.0.1",
            at: 0,
        });
        let (status, _) = read_headers(&mut reader, expired())
            .expect_err("a long dripped header line must not outlive the deadline");
        assert_eq!(status, "408 Request Timeout");
    }

    #[test]
    fn a_framed_request_inside_the_deadline_still_parses() {
        let mut reader = BufReader::new(Drip {
            data: b"Host: 127.0.0.1\r\n\r\n",
            at: 0,
        });
        let later = Instant::now() + Duration::from_secs(30);
        let headers = read_headers(&mut reader, later).expect("a framed header block must parse");
        assert_eq!(headers.get("host").map(String::as_str), Some("127.0.0.1"));
    }

    #[test]
    fn the_shared_line_reader_keeps_blocking_without_a_deadline() {
        let mut reader = BufReader::new(Drip {
            data: b"keep",
            at: 0,
        });
        let mut out = Vec::new();
        let read = crate::stdio::read_bounded_line_with_limit(&mut reader, &mut out, 16, None)
            .expect("stdio has no absolute deadline");
        assert_eq!(read, 4);
        assert_eq!(out, b"keep");
    }

    /// A deadline that is still ahead when the fill starts, so only a check inside the loop can
    /// catch a client that keeps the socket alive below the read timeout.
    #[test]
    fn the_fill_loop_checks_the_deadline_after_every_short_read() {
        let mut reader = BufReader::new(SlowDrip {
            data: b"xxxxxxxxxxxxxxxx",
            at: 0,
        });
        let mut body = vec![0u8; 16];
        let (status, msg) = fill_before_deadline(
            &mut reader,
            &mut body,
            Instant::now() + Duration::from_millis(10),
            "request body timeout",
            "truncated request body",
        )
        .expect_err("a deadline that passes mid-fill must stop the loop");
        assert_eq!(status, "408 Request Timeout");
        assert!(
            msg.contains("request body timeout"),
            "the client must learn which phase timed out, got {msg}"
        );
    }

    /// A blocking socket whose `SO_RCVTIMEO` fired reports `WouldBlock`; that is a timeout, and
    /// must not be reported to the client as a malformed request.
    #[test]
    fn a_stalled_socket_reads_as_a_timeout_not_a_bad_request() {
        struct Stalled;

        impl Read for Stalled {
            fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "resource temporarily unavailable",
                ))
            }
        }

        impl BufRead for Stalled {
            fn fill_buf(&mut self) -> io::Result<&[u8]> {
                Ok(&[])
            }

            fn consume(&mut self, _amt: usize) {}
        }

        let mut reader = BufReader::new(Stalled);
        let mut body = vec![0u8; 4];
        let (status, msg) = fill_before_deadline(
            &mut reader,
            &mut body,
            Instant::now() + Duration::from_secs(30),
            "request body timeout",
            "truncated request body",
        )
        .expect_err("a timed out read must not look like a completed body");
        assert_eq!(status, "408 Request Timeout");
        assert!(
            msg.contains("request body timeout"),
            "the client must learn which phase timed out, got {msg}"
        );
    }

    /// Byte-per-call reader that pauses, so a fixed deadline passes while the payload is still
    /// incomplete. The pre-check at the top of the caller cannot be what stops it.
    struct SlowDrip {
        data: &'static [u8],
        at: usize,
    }

    impl SlowDrip {
        fn drip(&self) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    impl Read for SlowDrip {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.drip();
            if self.at >= self.data.len() {
                return Ok(0);
            }
            buf[0] = self.data[self.at];
            self.at += 1;
            Ok(1)
        }
    }

    impl BufRead for SlowDrip {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            if self.at >= self.data.len() {
                self.drip();
            }
            Ok(&self.data[self.at..(self.at + 1).min(self.data.len())])
        }

        fn consume(&mut self, amt: usize) {
            self.at += amt;
        }
    }

    /// `0xc8` announces a 200 byte payload, delivered two milliseconds per byte — long enough that
    /// only a deadline inside the fill can end the read before the payload runs out.
    const fn chunk_fixture() -> [u8; 205] {
        let mut out = [0u8; 205];
        out[0] = b'c';
        out[1] = b'8';
        out[2] = b'\r';
        out[3] = b'\n';
        let mut index = 4;
        while index < out.len() {
            out[index] = b'y';
            index += 1;
        }
        out
    }

    const DRIPPING_CHUNK: &[u8] = &chunk_fixture();

    #[test]
    fn a_dripping_chunk_payload_stops_at_the_deadline() {
        let mut reader = BufReader::new(SlowDrip {
            data: DRIPPING_CHUNK,
            at: 0,
        });
        let (status, _) =
            read_chunked_body(&mut reader, Instant::now() + Duration::from_millis(50))
                .expect_err("a chunk announced but never delivered must not hold the connection");
        assert_eq!(status, "408 Request Timeout");
    }

    /// Sleeps in `fill_buf`, because the shared line reader reads through `BufRead` rather than
    /// `Read` and a fast `fill_buf` would finish the line before any deadline can pass.
    struct SlowLine {
        data: &'static [u8],
        at: usize,
    }

    impl Read for SlowLine {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let available = self.fill_buf()?;
            let take = available.len().min(buf.len());
            buf[..take].copy_from_slice(&available[..take]);
            self.consume(take);
            Ok(take)
        }
    }

    impl BufRead for SlowLine {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            std::thread::sleep(Duration::from_millis(2));
            Ok(&self.data[self.at..(self.at + 1).min(self.data.len())])
        }

        fn consume(&mut self, amt: usize) {
            self.at += amt;
        }
    }

    /// The header line is the first place a dripping client can hold a worker, and it is read by
    /// the shared line reader, so the deadline has to be checked inside that loop too.
    #[test]
    fn a_dripping_header_line_stops_at_the_deadline() {
        let mut reader = SlowLine {
            data: b"Host: 127.0.0.1:0 never terminated",
            at: 0,
        };
        let (status, _) = read_bounded_utf8_line(
            &mut reader,
            8192,
            "invalid headers",
            Instant::now() + Duration::from_millis(10),
        )
        .expect_err("a header line that never ends must not hold the connection");
        assert_eq!(status, "408 Request Timeout");
    }

    /// A blocking socket whose `SO_RCVTIMEO` fired reports `WouldBlock` out of `fill_buf`, so the
    /// line reader must classify it as a timeout rather than as a malformed header.
    #[test]
    fn a_stalled_header_line_reads_as_a_timeout_not_a_bad_request() {
        struct StalledFill;

        impl Read for StalledFill {
            fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "resource temporarily unavailable",
                ))
            }
        }

        impl BufRead for StalledFill {
            fn fill_buf(&mut self) -> io::Result<&[u8]> {
                Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "resource temporarily unavailable",
                ))
            }

            fn consume(&mut self, _amt: usize) {}
        }

        let (status, _) = read_bounded_utf8_line(
            &mut StalledFill,
            8192,
            "invalid headers",
            Instant::now() + Duration::from_secs(30),
        )
        .expect_err("a stalled socket must not look like a malformed header");
        assert_eq!(status, "408 Request Timeout");
    }
}
