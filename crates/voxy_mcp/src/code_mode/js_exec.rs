//! Isolated disposable Node.js `node:vm` sandbox for async TypeScript/JavaScript Code Mode.
//!
//! Spawns a bounded child `node` process with cleared environment (retaining only `PATH` to locate
//! `node`), strips TypeScript annotations via `node:module.stripTypeScriptTypes`, runs user code
//! inside `vm.createContext` with `codeGeneration: { strings: false, wasm: false }` and zero host
//! globals (`process`, `require`, `fetch`, `fs` are absent), and bridges `tools.*` / `voxy.*`
//! calls over newline-delimited stdio JSON-RPC governed by [`ExecTracker`].

use super::stash::SessionStash;
use super::tracker::ExecTracker;
use super::types::{ExecuteOptions, ExecuteReport, SearchOptions};
use crate::context::RequestContext;
use crate::router::McpHandler;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, RecvTimeoutError},
};
use std::time::Duration;

const POLL_QUANTUM_MS: u64 = 40;

const MAX_SANDBOX_LINE_BYTES: usize = 16 * 1024 * 1024;

const NODE_BOOTSTRAP_JS: &str = r"
'use strict';
const vm = require('node:vm');
const readline = require('node:readline');
const mod = require('node:module');

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
let initHandled = false;
let nextId = 1;
const pending = new Map();

function writeFrame(obj) {
  process.stdout.write(JSON.stringify(obj) + '\n');
}

const GUEST_INSTALLER_SRC = `(function(bridge) {
  'use strict';
  const gObj = Object;
  const gFreeze = Object.freeze;
  const gJsonParse = JSON.parse;
  const gJsonStringify = JSON.stringify;
  const gPromise = Promise;
  const gError = Error;
  const gString = String;
  const gSet = Set;
  return function installGuestApi(initJson) {
    const init = gJsonParse(initJson);
    function deepFreeze(v, seen = new gSet()) {
      if (v === null || typeof v !== 'object' || seen.has(v)) return v;
      seen.add(v);
      for (const k of gObj.keys(v)) deepFreeze(v[k], seen);
      return gFreeze(v);
    }
    function rpc(op, payloadObj) {
      const reqJson = gJsonStringify(payloadObj === undefined ? null : payloadObj);
      return new gPromise((resolve, reject) => {
        bridge(
          gString(op),
          reqJson,
          (okJson) => {
            try { resolve(gJsonParse(okJson)); }
            catch (e) { reject(new gError(gString(e))); }
          },
          (errMsg) => { reject(new gError(gString(errMsg))); }
        );
      });
    }
    const fmt = (v) => {
      if (typeof v === 'string') return v;
      try { return gJsonStringify(v); } catch { return gString(v); }
    };
    globalThis.console = gFreeze({
      log: (...a) => { bridge('log', a.map(fmt).join(' '), null, null); },
      info: (...a) => { bridge('log', '[info] ' + a.map(fmt).join(' '), null, null); },
      warn: (...a) => { bridge('log', '[warn] ' + a.map(fmt).join(' '), null, null); },
      error: (...a) => { bridge('log', '[error] ' + a.map(fmt).join(' '), null, null); },
    });
    const toolsObj = gObj.create(null);
    for (const name of init.toolNames) {
      toolsObj[name] = (args = {}) => rpc('tool', { name, args: args ?? {} });
    }
    globalThis.tools = gFreeze(toolsObj);
    const stashApi = gFreeze({
      put: (k, val) => rpc('stash_put', { key: gString(k), value: val ?? null }),
      get: (k) => rpc('stash_get', { key: gString(k) }),
      list: () => rpc('stash_list', {}),
      delete: (k) => rpc('stash_delete', { key: gString(k) }),
      clear: () => rpc('stash_clear', {}),
    });
    globalThis.voxy = gFreeze({
      call: (name, args = {}) => rpc('tool', { name: gString(name), args: args ?? {} }),
      callWithAttachments: (name, args = {}) => rpc('tool_full', { name: gString(name), args: args ?? {} }),
      readResource: (uri) => rpc('resource', { uri: gString(uri) }),
      search: (opts = {}) => rpc('search', opts ?? {}),
      stash: stashApi,
    });
    globalThis.input = deepFreeze(init.input ?? {});
    globalThis.structuredClone = (v) => v === undefined ? undefined : gJsonParse(gJsonStringify(v));
  };
})`;

async function runSandbox(init) {
  const ctx = vm.createContext(
    Object.create(null),
    {
      name: 'VoxyCodeModeSandbox',
      codeGeneration: { strings: false, wasm: false },
    }
  );
  const bridge = function(op, reqJson, onOk, onErr) {
    try {
      const opStr = String(op);
      if (opStr === 'log') {
        writeFrame({ kind: 'log', text: String(reqJson ?? '') });
        return;
      }
      const id = nextId++;
      const payload = JSON.parse(String(reqJson ?? 'null'));
      pending.set(id, { onOk, onErr });
      writeFrame({ kind: 'rpc', id, op: opStr, payload });
    } catch (hostErr) {
      const msg = hostErr && hostErr.message ? String(hostErr.message) : String(hostErr);
      if (typeof onErr === 'function') onErr(msg);
    }
  };
  Object.setPrototypeOf(bridge, null);
  Object.freeze(bridge);

  const installGuestApi = vm.runInContext(GUEST_INSTALLER_SRC, ctx)(bridge);
  installGuestApi(JSON.stringify({ toolNames: init.toolNames ?? [], input: init.input ?? {} }));

  const wrappedTs = `(async () => {\nconst __out = await (async () => {\n${init.code}\n})();\nreturn __out === undefined ? 'null' : JSON.stringify(__out);\n})()`;
  const runnableJs = typeof mod.stripTypeScriptTypes === 'function'
    ? mod.stripTypeScriptTypes(wrappedTs, { mode: 'strip' })
    : wrappedTs;

  const script = new vm.Script(runnableJs, { filename: 'codemode_user_script.ts' });
  const rawJson = await script.runInContext(ctx);
  const normalized = typeof rawJson === 'string' ? JSON.parse(rawJson) : null;
  writeFrame({ kind: 'done', ok: true, result: normalized });
}

rl.on('line', (line) => {
  if (!line.trim()) return;
  let msg;
  try { msg = JSON.parse(line); } catch { return; }
  if (!initHandled && msg.kind === 'init') {
    initHandled = true;
    runSandbox(msg).catch((err) => {
      const text = err && err.stack ? String(err.stack) : String(err);
      writeFrame({ kind: 'done', ok: false, error: text });
    }).finally(() => {
      setTimeout(() => process.exit(0), 5);
    });
    return;
  }
  if (msg.kind === 'reply') {
    const waiter = pending.get(msg.id);
    if (!waiter) return;
    pending.delete(msg.id);
    if (msg.ok) {
      const valJson = JSON.stringify(msg.value === undefined ? null : msg.value);
      waiter.onOk(valJson);
    } else {
      waiter.onErr(String(msg.error || 'host RPC error'));
    }
  }
});
";

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SandboxFrame {
    Log {
        text: String,
    },
    Rpc {
        id: u64,
        op: String,
        #[serde(default)]
        payload: Value,
    },
    Done {
        ok: bool,
        #[serde(default)]
        result: Value,
        #[serde(default)]
        error: Option<String>,
    },
}

#[derive(Debug, Serialize)]
struct ReplyFrame {
    kind: &'static str,
    id: u64,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

pub(crate) fn execute_js_script<H: McpHandler>(
    handler: Arc<H>,
    stash: Arc<SessionStash>,
    ctx: &RequestContext,
    opts: &ExecuteOptions,
) -> Result<ExecuteReport, String> {
    let tool_names: Vec<String> = handler.list_tools().into_iter().map(|t| t.name).collect();
    let mut tracker = ExecTracker::new(handler, stash, ctx.clone(), opts);
    tracker.check_alive()?;
    let (child_guard, mut stdin, rx, stderr_tail) = spawn_node_sandbox()?;
    send_json_line(
        &mut stdin,
        &json!({
            "kind": "init",
            "code": opts.code,
            "input": opts.input,
            "toolNames": tool_names,
        }),
    )?;

    let result_val = drive_rpc_loop(&mut tracker, &mut stdin, &rx, &stderr_tail)?;
    drop(stdin);
    drop(child_guard);
    tracker.finish("typescript", result_val)
}

fn spawn_node_sandbox() -> Result<
    (
        ChildGuard,
        ChildStdin,
        mpsc::Receiver<Result<String, String>>,
        Arc<Mutex<String>>,
    ),
    String,
> {
    let node_bin = std::env::var("VOXY_NODE_BIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "node".to_owned());
    let mut cmd = Command::new(&node_bin);
    cmd.env_clear();
    if let Ok(path) = std::env::var("PATH") {
        cmd.env("PATH", path);
    }
    cmd.arg("--permission")
        .arg("--no-warnings")
        .arg("--max-old-space-size=128")
        .arg("-e")
        .arg(NODE_BOOTSTRAP_JS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| {
        format!("failed to spawn `{node_bin}` for TypeScript Code Mode ({e}); install Node.js >= 22 or pass `language: \"rush\"`")
    })?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "missing sandbox stdin pipe".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "missing sandbox stdout pipe".to_owned())?;
    let stderr_tail = Arc::new(Mutex::new(String::new()));
    if let Some(stderr) = child.stderr.take() {
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let text = line.trim();
                        if !text.is_empty() {
                            let mut guard = tail
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            guard.clear();
                            guard.extend(text.chars().take(512));
                        }
                    }
                }
            }
        });
    }
    let (tx, rx) = mpsc::sync_channel(64);
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::with_capacity(4096);
        loop {
            buf.clear();
            match crate::stdio::read_bounded_line_with_limit(
                &mut reader,
                &mut buf,
                MAX_SANDBOX_LINE_BYTES,
            ) {
                Ok(0) => break,
                Ok(_) if buf.len() > MAX_SANDBOX_LINE_BYTES => {
                    let _ = tx.send(Err("sandbox stdout frame exceeded 16 MiB limit".to_owned()));
                    break;
                }
                Ok(_) => {
                    let mapped = String::from_utf8(buf.clone())
                        .map_err(|e| format!("sandbox stdout UTF-8 error: {e}"));
                    if tx.send(mapped).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(format!("sandbox stdout read error: {e}")));
                    break;
                }
            }
        }
    });
    Ok((ChildGuard(child), stdin, rx, stderr_tail))
}

fn drive_rpc_loop<H: McpHandler>(
    tracker: &mut ExecTracker<H>,
    stdin: &mut ChildStdin,
    rx: &mpsc::Receiver<Result<String, String>>,
    stderr_tail: &Arc<Mutex<String>>,
) -> Result<Value, String> {
    loop {
        let remaining = tracker.remaining_timeout()?;
        let wait = remaining.min(Duration::from_millis(POLL_QUANTUM_MS));
        let raw_line = match rx.recv_timeout(wait) {
            Ok(Ok(line)) => line,
            Ok(Err(err)) => return Err(err),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                // The Node bootstrap can die before emitting a frame (e.g. a broken
                // node binary / missing shared library). Give the stderr reader a
                // moment to capture the last line so the failure is diagnosable.
                std::thread::sleep(Duration::from_millis(20));
                let tail = stderr_tail
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                let mut message =
                    "Code Mode sandbox terminated unexpectedly before returning a result"
                        .to_owned();
                if !tail.is_empty() {
                    message.push_str(": ");
                    message.push_str(&tail);
                }
                return Err(message);
            }
        };
        if raw_line.trim().is_empty() {
            continue;
        }
        let frame: SandboxFrame = serde_json::from_str(&raw_line)
            .map_err(|e| format!("malformed sandbox protocol frame: {e}"))?;
        match frame {
            SandboxFrame::Log { text } => tracker.push_log(&text),
            SandboxFrame::Rpc { id, op, payload } => {
                let outcome = handle_sandbox_rpc(tracker, &op, payload);
                let reply = match outcome {
                    Ok(val) => ReplyFrame {
                        kind: "reply",
                        id,
                        ok: true,
                        value: Some(val),
                        error: None,
                    },
                    Err(err) => ReplyFrame {
                        kind: "reply",
                        id,
                        ok: false,
                        value: None,
                        error: Some(err),
                    },
                };
                send_json_line(stdin, &reply)?;
            }
            SandboxFrame::Done { ok, result, error } => {
                return if ok {
                    Ok(result)
                } else {
                    Err(error.unwrap_or_else(|| "Code Mode script failed".to_owned()))
                };
            }
        }
    }
}

fn handle_sandbox_rpc<H: McpHandler>(
    tracker: &mut ExecTracker<H>,
    op: &str,
    payload: Value,
) -> Result<Value, String> {
    match op {
        "tool" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing tool name".to_owned())?;
            let args = payload.get("args").cloned().unwrap_or_else(|| json!({}));
            Ok(tracker.call_backend_tool(name, args)?.value)
        }
        "tool_full" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing tool name".to_owned())?;
            let args = payload.get("args").cloned().unwrap_or_else(|| json!({}));
            let outcome = tracker.call_backend_tool(name, args)?;
            Ok(json!({
                "data": outcome.value,
                "attachments": outcome.sandbox_attachments,
            }))
        }
        "resource" => {
            let uri = payload
                .get("uri")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing resource uri".to_owned())?;
            tracker.read_resource(uri)
        }
        "search" => {
            let opts = parse_search_payload(&payload);
            tracker.search(&opts)
        }
        "stash_put" => {
            let key = payload
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing stash key".to_owned())?;
            let val = payload.get("value").unwrap_or(&Value::Null);
            let summary = tracker.stash_put(key, val)?;
            serde_json::to_value(summary).map_err(|e| e.to_string())
        }
        "stash_get" => {
            let key = payload
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing stash key".to_owned())?;
            tracker.stash_get(key)
        }
        "stash_list" => {
            let entries = tracker.stash_list()?;
            serde_json::to_value(entries).map_err(|e| e.to_string())
        }
        "stash_delete" => {
            let key = payload
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing stash key".to_owned())?;
            Ok(Value::Bool(tracker.stash_delete(key)?))
        }
        "stash_clear" => Ok(json!({ "cleared": tracker.stash_clear()? })),
        other => Err(format!("unsupported sandbox RPC operation `{other}`")),
    }
}

fn parse_search_payload(payload: &Value) -> SearchOptions {
    let query = payload
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let domain = payload
        .get("domain")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let limit = payload
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(20, |n| usize::try_from(n).unwrap_or(20).clamp(1, 100));
    SearchOptions {
        query,
        domain,
        read_only_only: payload
            .get("read_only_only")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        include_schemas: payload
            .get("include_schemas")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        include_typescript: payload
            .get("include_typescript")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        include_rush: payload
            .get("include_rush")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        limit,
    }
}

fn send_json_line<T: Serialize>(stdin: &mut ChildStdin, msg: &T) -> Result<(), String> {
    let encoded = serde_json::to_string(msg).map_err(|e| format!("encode RPC message: {e}"))?;
    stdin
        .write_all(encoded.as_bytes())
        .and_then(|()| stdin.write_all(b"\n"))
        .and_then(|()| stdin.flush())
        .map_err(|e| format!("write to sandbox stdin failed: {e}"))
}
