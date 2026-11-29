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
    Arc,
    mpsc::{self, RecvTimeoutError},
};
use std::time::Duration;

const POLL_QUANTUM_MS: u64 = 40;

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

function hostRpc(op, payload) {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    writeFrame({ kind: 'rpc', id, op, payload });
  });
}

function formatItem(v) {
  if (typeof v === 'string') return v;
  try { return JSON.stringify(v); } catch { return String(v); }
}

function deepFreeze(val, seen = new Set()) {
  if (val === null || typeof val !== 'object' || seen.has(val)) return val;
  seen.add(val);
  for (const k of Object.keys(val)) deepFreeze(val[k], seen);
  return Object.freeze(val);
}

async function runSandbox(init) {
  const safeConsole = Object.freeze({
    log: (...a) => writeFrame({ kind: 'log', text: a.map(formatItem).join(' ') }),
    info: (...a) => writeFrame({ kind: 'log', text: '[info] ' + a.map(formatItem).join(' ') }),
    warn: (...a) => writeFrame({ kind: 'log', text: '[warn] ' + a.map(formatItem).join(' ') }),
    error: (...a) => writeFrame({ kind: 'log', text: '[error] ' + a.map(formatItem).join(' ') }),
  });

  const toolsObj = Object.create(null);
  for (const name of init.toolNames) {
    toolsObj[name] = (args = {}) => hostRpc('tool', { name, args: args ?? {} });
  }
  Object.freeze(toolsObj);

  const stashApi = Object.freeze({
    put: (key, value) => hostRpc('stash_put', { key: String(key), value: value ?? null }),
    get: (key) => hostRpc('stash_get', { key: String(key) }),
    list: () => hostRpc('stash_list', {}),
    delete: (key) => hostRpc('stash_delete', { key: String(key) }),
    clear: () => hostRpc('stash_clear', {}),
  });

  const voxyApi = Object.freeze({
    call: (name, args = {}) => hostRpc('tool', { name: String(name), args: args ?? {} }),
    callWithAttachments: (name, args = {}) =>
      hostRpc('tool_full', { name: String(name), args: args ?? {} }),
    readResource: (uri) => hostRpc('resource', { uri: String(uri) }),
    search: (options = {}) => hostRpc('search', options ?? {}),
    stash: stashApi,
  });

  const frozenInput = deepFreeze(structuredClone(init.input ?? {}));
  const ctx = vm.createContext(
    {
      tools: toolsObj,
      voxy: voxyApi,
      input: frozenInput,
      console: safeConsole,
      structuredClone,
      TextEncoder,
      TextDecoder,
      URL,
      URLSearchParams,
    },
    {
      name: 'VoxyCodeModeSandbox',
      codeGeneration: { strings: false, wasm: false },
    }
  );

  const wrappedTs = `(async () => {\n${init.code}\n})()`;
  const runnableJs = typeof mod.stripTypeScriptTypes === 'function'
    ? mod.stripTypeScriptTypes(wrappedTs, { mode: 'strip' })
    : wrappedTs;

  const script = new vm.Script(runnableJs, { filename: 'codemode_user_script.ts' });
  const rawResult = await script.runInContext(ctx);
  const normalized = rawResult === undefined ? null : JSON.parse(JSON.stringify(rawResult));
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
    if (msg.ok) waiter.resolve(msg.value);
    else waiter.reject(new Error(msg.error || 'host RPC error'));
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
    let (mut child_guard, mut stdin, rx) = spawn_node_sandbox()?;
    send_json_line(
        &mut stdin,
        &json!({
            "kind": "init",
            "code": opts.code,
            "input": opts.input,
            "toolNames": tool_names,
        }),
    )?;

    let result_val = drive_rpc_loop(&mut tracker, &mut stdin, &rx)?;
    drop(stdin);
    let _ = child_guard.0.wait();
    tracker.finish("typescript", result_val)
}

fn spawn_node_sandbox() -> Result<
    (
        ChildGuard,
        ChildStdin,
        mpsc::Receiver<Result<String, String>>,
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
    cmd.arg("--max-old-space-size=128")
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
    if let Some(stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            let mut sink = std::io::sink();
            let _ = std::io::copy(&mut BufReader::new(stderr), &mut sink);
        });
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let mapped = line.map_err(|e| format!("sandbox stdout read error: {e}"));
            if tx.send(mapped).is_err() {
                break;
            }
        }
    });
    Ok((ChildGuard(child), stdin, rx))
}

fn drive_rpc_loop<H: McpHandler>(
    tracker: &mut ExecTracker<H>,
    stdin: &mut ChildStdin,
    rx: &mpsc::Receiver<Result<String, String>>,
) -> Result<Value, String> {
    loop {
        let remaining = tracker.remaining_timeout()?;
        let wait = remaining.min(Duration::from_millis(POLL_QUANTUM_MS));
        let raw_line = match rx.recv_timeout(wait) {
            Ok(Ok(line)) => line,
            Ok(Err(err)) => return Err(err),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(
                    "Code Mode sandbox terminated unexpectedly before returning a result"
                        .to_owned(),
                );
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
