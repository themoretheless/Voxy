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
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, RecvTimeoutError},
};
use std::time::Duration;

const POLL_QUANTUM_MS: u64 = 40;
const MIN_NODE_MAJOR: u64 = 22;
const MAX_NODE_STDERR_TAIL_CHARS: usize = 2048;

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
    let node_bin = configured_node_binary();
    preflight_node_runtime(&node_bin)?;
    let (mut child_guard, mut stdin, rx, stderr_tail) = spawn_node_sandbox(&node_bin)?;
    send_json_line(
        &mut stdin,
        &json!({
            "kind": "init",
            "code": opts.code,
            "input": opts.input,
            "toolNames": tool_names,
        }),
    )?;

    let result_val = drive_rpc_loop(
        &mut tracker,
        &mut stdin,
        &rx,
        &stderr_tail,
        &mut child_guard.0,
        &node_bin,
    )?;
    drop(stdin);
    drop(child_guard);
    tracker.finish("typescript", result_val)
}

fn configured_node_binary() -> String {
    std::env::var("VOXY_NODE_BIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "node".to_owned())
}

fn node_command(node_bin: &str) -> Command {
    let mut command = Command::new(node_bin);
    command.env_clear();
    if let Ok(path) = std::env::var("PATH") {
        command.env("PATH", path);
    }
    // Windows OpenSSL/CNG crypto initialization in Node fails its CSPRNG
    // assertion on `node -e` unless `SystemRoot`/`windir` are present (running
    // only `node --version` in preflight succeeds without them).
    #[cfg(windows)]
    for key in ["SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT"] {
        if let Ok(value) = std::env::var(key) {
            command.env(key, value);
        }
    }
    command
}

#[cfg(test)]
mod command_env_tests {
    use super::*;

    #[test]
    fn node_command_forwards_bootstrap_os_env_without_parent_leaks() {
        let command = node_command("node");
        let keys: Vec<std::ffi::OsString> = command.get_envs().map(|(key, _)| key.into()).collect();
        assert!(keys.iter().any(|key| key == "PATH"));
        #[cfg(windows)]
        assert!(keys.iter().any(|key| key == "SystemRoot"));
        assert!(!keys.iter().any(|key| key == "HOME" || key == "USERPROFILE"));
    }
}

fn bounded_text_tail(text: &str) -> String {
    let char_count = text.chars().count();
    text.chars()
        .skip(char_count.saturating_sub(MAX_NODE_STDERR_TAIL_CHARS))
        .collect()
}

fn append_bounded_text_tail(tail: &mut String, text: &str) {
    tail.push_str(text);
    tail.push('\n');
    if tail.chars().count() > MAX_NODE_STDERR_TAIL_CHARS {
        let bounded = bounded_text_tail(tail);
        *tail = bounded;
    }
}

fn describe_exit_status(status: ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return format!("terminated by signal {signal}");
        }
    }
    status.code().map_or_else(
        || format!("exit status {status}"),
        |code| format!("exit code {code}"),
    )
}

fn preflight_node_runtime(node_bin: &str) -> Result<(), String> {
    let output = node_command(node_bin)
        .arg("--version")
        .output()
        .map_err(|error| {
            format!(
                "TypeScript Code Mode Node preflight could not execute configured binary \
                 `{node_bin}`: {error}; Node.js >= {MIN_NODE_MAJOR} is required"
            )
        })?;
    if !output.status.success() {
        let status = describe_exit_status(output.status);
        let stderr = bounded_text_tail(&String::from_utf8_lossy(&output.stderr));
        return Err(format!(
            "TypeScript Code Mode Node preflight failed for configured binary `{node_bin}`: \
             {status}; stderr tail: {}",
            stderr.trim()
        ));
    }

    let version = String::from_utf8_lossy(&output.stdout);
    let version = version.trim();
    let major = version
        .strip_prefix('v')
        .and_then(|rest| rest.split('.').next())
        .and_then(|major| major.parse::<u64>().ok());
    match major {
        Some(major) if major >= MIN_NODE_MAJOR => Ok(()),
        Some(_) => Err(format!(
            "TypeScript Code Mode requires Node.js >= {MIN_NODE_MAJOR}: configured binary \
             `{node_bin}` reports `{version}`"
        )),
        None => {
            let stderr = bounded_text_tail(&String::from_utf8_lossy(&output.stderr));
            Err(format!(
                "TypeScript Code Mode Node preflight received an invalid --version response \
                 from configured binary `{node_bin}`: `{}`; stderr tail: {}",
                bounded_text_tail(version),
                stderr.trim()
            ))
        }
    }
}

fn spawn_node_sandbox(
    node_bin: &str,
) -> Result<
    (
        ChildGuard,
        ChildStdin,
        mpsc::Receiver<Result<String, String>>,
        Arc<Mutex<String>>,
    ),
    String,
> {
    let mut cmd = node_command(node_bin);
    cmd.arg("--permission")
        .arg("--no-warnings")
        .arg("--max-old-space-size=128")
        .arg("-e")
        .arg(NODE_BOOTSTRAP_JS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|error| {
        format!(
            "TypeScript Code Mode could not spawn configured Node binary `{node_bin}` \
             after preflight: {error}"
        )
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
                            append_bounded_text_tail(&mut guard, text);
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
    child: &mut Child,
    node_bin: &str,
) -> Result<Value, String> {
    let mut saw_protocol_frame = false;
    loop {
        let remaining = tracker.remaining_timeout()?;
        let wait = remaining.min(Duration::from_millis(POLL_QUANTUM_MS));
        let raw_line = match rx.recv_timeout(wait) {
            Ok(Ok(line)) => line,
            Ok(Err(err)) => return Err(err),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                // Stdout EOF can race process exit and the stderr reader. Poll for
                // a bounded interval so the diagnostic includes the real status.
                let mut exit_status = None;
                let mut status_error = None;
                for _ in 0..5 {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            exit_status = Some(status);
                            break;
                        }
                        Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                        Err(error) => {
                            status_error = Some(error);
                            break;
                        }
                    }
                }
                let status = if let Some(status) = exit_status {
                    describe_exit_status(status)
                } else if let Some(error) = status_error {
                    format!("exit status unavailable: {error}")
                } else {
                    "exit status unavailable: process is still running".to_owned()
                };
                let phase = if saw_protocol_frame {
                    "after protocol frames but before returning a result"
                } else {
                    "before the first protocol frame"
                };
                let tail = stderr_tail
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                let mut message = format!(
                    "Code Mode Node sandbox exited {phase}: configured binary \
                     `{node_bin}`, {status}"
                );
                if !tail.trim().is_empty() {
                    message.push_str("; stderr tail: ");
                    message.push_str(tail.trim());
                }
                return Err(message);
            }
        };
        if raw_line.trim().is_empty() {
            continue;
        }
        let frame: SandboxFrame = serde_json::from_str(&raw_line)
            .map_err(|e| format!("malformed sandbox protocol frame: {e}"))?;
        saw_protocol_frame = true;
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_SCRATCH: AtomicU64 = AtomicU64::new(0);

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn scratch() -> Scratch {
        let sequence = NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-node-preflight-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create isolated Node preflight scratch directory");
        Scratch(path)
    }

    fn wrapper(scratch: &Scratch, source: &str) -> PathBuf {
        let path = scratch.0.join("node-wrapper");
        // A test on another thread may fork while this process has the file open
        // for writing. That child keeps the descriptor until it execs, and running
        // the wrapper meanwhile fails with ETXTBSY. Only a separate process, gone
        // before the wrapper runs, ever opens the file for writing.
        let mut writer = Command::new("/bin/sh")
            .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
            .arg(&path)
            .stdin(Stdio::piped())
            .spawn()
            .expect("start Node wrapper writer");
        writer
            .stdin
            .take()
            .expect("wrapper writer stdin")
            .write_all(source.as_bytes())
            .expect("write Node wrapper");
        assert!(writer.wait().expect("wait for wrapper writer").success());
        path
    }

    fn missing_binary(scratch: &Scratch) -> PathBuf {
        scratch.0.join("missing-node")
    }

    fn assert_configured_binary(error: &str, binary: &Path) {
        assert!(
            error.contains(&format!("configured binary `{}`", binary.display())),
            "diagnostic should name only the configured binary: {error}"
        );
    }

    #[test]
    fn preflight_reports_missing_binary() {
        let scratch = scratch();
        let binary = missing_binary(&scratch);
        let error = preflight_node_runtime(binary.to_str().unwrap()).unwrap_err();
        assert!(error.contains("could not execute"), "{error}");
        assert_configured_binary(&error, &binary);
    }

    #[test]
    fn preflight_rejects_node_older_than_22() {
        let scratch = scratch();
        let binary = wrapper(&scratch, "#!/bin/sh\nprintf '%s\\n' 'v20.19.0'\n");
        let error = preflight_node_runtime(binary.to_str().unwrap()).unwrap_err();
        assert!(error.contains("requires Node.js >= 22"), "{error}");
        assert!(error.contains("v20.19.0"), "{error}");
        assert_configured_binary(&error, &binary);
    }

    #[test]
    fn preflight_reports_wrapper_exit_and_bounded_stderr() {
        let scratch = scratch();
        let binary = wrapper(
            &scratch,
            "#!/bin/sh\nprintf '%s\\n' 'wrapper exploded' >&2\nexit 47\n",
        );
        let error = preflight_node_runtime(binary.to_str().unwrap()).unwrap_err();
        assert!(error.contains("exit code 47"), "{error}");
        assert!(error.contains("wrapper exploded"), "{error}");
        assert_configured_binary(&error, &binary);

        let mut tail = String::new();
        append_bounded_text_tail(&mut tail, &"x".repeat(MAX_NODE_STDERR_TAIL_CHARS * 2));
        assert_eq!(tail.chars().count(), MAX_NODE_STDERR_TAIL_CHARS);
    }

    #[test]
    fn preflight_accepts_supported_node_version() {
        let scratch = scratch();
        let binary = wrapper(&scratch, "#!/bin/sh\nprintf '%s\\n' 'v22.14.0'\n");
        preflight_node_runtime(binary.to_str().unwrap()).expect("Node 22 must be accepted");
    }
}
