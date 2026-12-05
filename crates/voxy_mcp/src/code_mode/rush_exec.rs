//! In-process embedded Rush (`themoretheless-tokenizer-rush`) sandbox for Code Mode.

use super::stash::SessionStash;
use super::tracker::ExecTracker;
use super::types::{ExecuteOptions, ExecuteReport, SearchOptions};
use crate::context::RequestContext;
use crate::router::McpHandler;
use rush::{
    CancellationToken, ExecutionLimits, HostRegistration, Program, Value as RushVal, ValueType,
};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

const RUSH_STEPS_BUDGET: usize = 250_000;
const RUSH_MAX_DEPTH: usize = 48;
const RUSH_MAX_COLLECTION_ITEMS: usize = 16_384;
const RUSH_MAX_STRING_BYTES: usize = 4 * 1024 * 1024;

pub fn check_rush_syntax(source: &str) -> Result<(), String> {
    let cleaned = dedent_source(source);
    Program::compile(&cleaned)
        .map(|_| ())
        .map_err(|e| format_rush_error(&e))
}

pub(crate) fn execute_rush_script<H: McpHandler + 'static>(
    handler: Arc<H>,
    stash: Arc<SessionStash>,
    ctx: &RequestContext,
    opts: &ExecuteOptions,
) -> Result<ExecuteReport, String> {
    let cleaned = dedent_source(&opts.code);
    let program = Program::compile(&cleaned).map_err(|e| format_rush_error(&e))?;
    let limits = ExecutionLimits {
        steps: RUSH_STEPS_BUDGET,
        max_depth: RUSH_MAX_DEPTH,
        max_collection_items: RUSH_MAX_COLLECTION_ITEMS,
        max_string_bytes: RUSH_MAX_STRING_BYTES,
    };
    let rush_cancel = CancellationToken::default();
    if ctx.is_cancelled() {
        rush_cancel.cancel();
    }
    let input_json_str =
        serde_json::to_string(&opts.input).map_err(|e| format!("serialize input: {e}"))?;
    let rush_input = json_to_rush(&opts.input)?;

    let tracker = Rc::new(RefCell::new(ExecTracker::new(
        handler,
        stash,
        ctx.clone(),
        opts,
    )));
    let contextual = build_host_registrations(&tracker, &rush_cancel, input_json_str);
    let inputs = [("input", rush_input)];

    let instance = program
        .instantiate(limits, &rush_cancel, &inputs, &[], &contextual, &[])
        .map_err(|e| format_rush_error(&e))?;
    let result_json = rush_to_json(instance.initial_value())?;
    drop(instance);
    drop(contextual);

    let final_tracker = Rc::try_unwrap(tracker)
        .map_err(|_| "internal Rush host reference leak".to_owned())?
        .into_inner();
    final_tracker.finish("rush", result_json)
}

fn build_host_registrations<H: McpHandler + 'static>(
    tracker: &Rc<RefCell<ExecTracker<H>>>,
    rush_cancel: &CancellationToken,
    input_json_str: String,
) -> Vec<HostRegistration> {
    let mut regs = Vec::with_capacity(14);
    regs.push(HostRegistration::new(
        "input_json",
        vec![],
        ValueType::String,
        move |_, _| Ok(RushVal::String(input_json_str.clone())),
    ));
    register_mcp_hosts(&mut regs, tracker, rush_cancel);
    register_stash_hosts(&mut regs, tracker, rush_cancel);
    register_json_hosts(&mut regs, tracker, rush_cancel);
    let t = tracker.clone();
    regs.push(HostRegistration::new(
        "log_msg",
        vec![ValueType::String],
        ValueType::Null,
        move |args, _| {
            let RushVal::String(msg) = &args[0] else {
                return Err("expected string".to_owned());
            };
            t.borrow_mut().push_log(msg);
            Ok(RushVal::Null)
        },
    ));
    regs
}

fn register_mcp_hosts<H: McpHandler + 'static>(
    regs: &mut Vec<HostRegistration>,
    tracker: &Rc<RefCell<ExecTracker<H>>>,
    rush_cancel: &CancellationToken,
) {
    let t = tracker.clone();
    let cancel = rush_cancel.clone();
    regs.push(HostRegistration::new(
        "mcp_call",
        vec![ValueType::String, ValueType::String],
        ValueType::String,
        move |args, _| {
            let (RushVal::String(tool), RushVal::String(raw_args)) = (&args[0], &args[1]) else {
                return Err("expected (tool, args_json)".to_owned());
            };
            let parsed = parse_json_arg(raw_args)?;
            let res = t.borrow_mut().call_backend_tool(tool, parsed);
            if res.is_err() && t.borrow().check_alive().is_err() {
                cancel.cancel();
            }
            let outcome = res?;
            serde_json::to_string(&outcome.value)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));

    let t = tracker.clone();
    regs.push(HostRegistration::new(
        "mcp_call_full",
        vec![ValueType::String, ValueType::String],
        ValueType::String,
        move |args, _| {
            let (RushVal::String(tool), RushVal::String(raw_args)) = (&args[0], &args[1]) else {
                return Err("expected (tool, args_json)".to_owned());
            };
            let parsed = parse_json_arg(raw_args)?;
            let outcome = t.borrow_mut().call_backend_tool(tool, parsed)?;
            let payload = json!({
                "data": outcome.value,
                "attachments": outcome.sandbox_attachments,
            });
            serde_json::to_string(&payload)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));

    let t = tracker.clone();
    regs.push(HostRegistration::new(
        "mcp_resource",
        vec![ValueType::String],
        ValueType::String,
        move |args, _| {
            let RushVal::String(uri) = &args[0] else {
                return Err("expected uri".to_owned());
            };
            let val = t.borrow().read_resource(uri)?;
            serde_json::to_string(&val)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));

    let t = tracker.clone();
    regs.push(HostRegistration::new(
        "mcp_search",
        vec![ValueType::String],
        ValueType::String,
        move |args, _| {
            let RushVal::String(q) = &args[0] else {
                return Err("expected query".to_owned());
            };
            let opts = SearchOptions {
                query: (!q.trim().is_empty()).then(|| q.clone()),
                limit: 25,
                ..SearchOptions::default()
            };
            let val = t.borrow().search(&opts)?;
            serde_json::to_string(&val)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));
}

fn check_rush_alive<H: McpHandler>(
    tracker: &Rc<RefCell<ExecTracker<H>>>,
    cancel: &CancellationToken,
) -> Result<(), String> {
    if let Err(err) = tracker.borrow().check_alive() {
        cancel.cancel();
        return Err(err);
    }
    Ok(())
}

fn register_stash_hosts<H: McpHandler + 'static>(
    regs: &mut Vec<HostRegistration>,
    tracker: &Rc<RefCell<ExecTracker<H>>>,
    rush_cancel: &CancellationToken,
) {
    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "stash_put",
        vec![ValueType::String, ValueType::String],
        ValueType::String,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let (RushVal::String(key), RushVal::String(raw_val)) = (&args[0], &args[1]) else {
                return Err("expected (key, json_str)".to_owned());
            };
            let val: Value = serde_json::from_str(raw_val)
                .map_err(|e| format!("invalid JSON for stash_put: {e}"))?;
            let summary = t.borrow_mut().stash_put(key, &val)?;
            serde_json::to_string(&summary)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));

    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "stash_get",
        vec![ValueType::String],
        ValueType::String,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let RushVal::String(key) = &args[0] else {
                return Err("expected key".to_owned());
            };
            let val = t.borrow_mut().stash_get(key)?;
            serde_json::to_string(&val)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));

    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "stash_list",
        vec![],
        ValueType::String,
        move |_, _| {
            check_rush_alive(&t, &c)?;
            let entries = t.borrow_mut().stash_list()?;
            serde_json::to_string(&entries)
                .map_err(|e| e.to_string())
                .map(RushVal::String)
        },
    ));

    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "stash_delete",
        vec![ValueType::String],
        ValueType::Bool,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let RushVal::String(key) = &args[0] else {
                return Err("expected key".to_owned());
            };
            t.borrow_mut().stash_delete(key).map(RushVal::Bool)
        },
    ));

    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "stash_clear",
        vec![],
        ValueType::Number,
        move |_, _| {
            check_rush_alive(&t, &c)?;
            let count = t.borrow_mut().stash_clear()?;
            Ok(RushVal::Number(count as f64))
        },
    ));
}

fn register_json_hosts<H: McpHandler + 'static>(
    regs: &mut Vec<HostRegistration>,
    tracker: &Rc<RefCell<ExecTracker<H>>>,
    rush_cancel: &CancellationToken,
) {
    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "json_get",
        vec![ValueType::String, ValueType::String],
        ValueType::String,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let (RushVal::String(raw), RushVal::String(ptr)) = (&args[0], &args[1]) else {
                return Err("expected (json_str, pointer)".to_owned());
            };
            let target = resolve_pointer(raw, ptr)?;
            Ok(RushVal::String(match target {
                Some(Value::String(s)) => s,
                Some(other) => serde_json::to_string(&other).map_err(|e| e.to_string())?,
                None => "null".to_owned(),
            }))
        },
    ));
    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "json_num",
        vec![ValueType::String, ValueType::String],
        ValueType::Number,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let (RushVal::String(raw), RushVal::String(ptr)) = (&args[0], &args[1]) else {
                return Err("expected (json_str, pointer)".to_owned());
            };
            let v = parse_json_str(raw)?;
            let target = pointer_ref(&v, ptr);
            target
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("JSON path `{ptr}` is not a finite number"))
                .map(RushVal::Number)
        },
    ));
    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "json_bool",
        vec![ValueType::String, ValueType::String],
        ValueType::Bool,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let (RushVal::String(raw), RushVal::String(ptr)) = (&args[0], &args[1]) else {
                return Err("expected (json_str, pointer)".to_owned());
            };
            let v = parse_json_str(raw)?;
            let target = pointer_ref(&v, ptr);
            target
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("JSON path `{ptr}` is not a boolean"))
                .map(RushVal::Bool)
        },
    ));
    let (t, c) = (tracker.clone(), rush_cancel.clone());
    regs.push(HostRegistration::new(
        "json_len",
        vec![ValueType::String, ValueType::String],
        ValueType::Number,
        move |args, _| {
            check_rush_alive(&t, &c)?;
            let (RushVal::String(raw), RushVal::String(ptr)) = (&args[0], &args[1]) else {
                return Err("expected (json_str, pointer)".to_owned());
            };
            let v = parse_json_str(raw)?;
            let Some(target) = pointer_ref(&v, ptr) else {
                return Ok(RushVal::Number(0.0));
            };
            let len = match target {
                Value::Array(a) => a.len(),
                Value::Object(m) => m.len(),
                Value::String(s) => s.chars().count(),
                _ => 0,
            };
            Ok(RushVal::Number(len as f64))
        },
    ));
}

fn parse_json_arg(raw: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(trimmed).map_err(|e| format!("invalid tool arguments JSON: {e}"))
}

fn parse_json_str(raw: &str) -> Result<Value, String> {
    serde_json::from_str(raw).map_err(|e| format!("invalid JSON string: {e}"))
}

fn resolve_pointer(raw: &str, ptr: &str) -> Result<Option<Value>, String> {
    let v = parse_json_str(raw)?;
    Ok(pointer_ref(&v, ptr).cloned())
}

fn pointer_ref<'a>(v: &'a Value, ptr: &str) -> Option<&'a Value> {
    let trimmed = ptr.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return Some(v);
    }
    if trimmed.starts_with('/') {
        v.pointer(trimmed)
    } else {
        let normalized = format!("/{}", trimmed.replace('.', "/"));
        v.pointer(&normalized)
    }
}

pub(crate) fn json_to_rush(value: &Value) -> Result<RushVal<'static>, String> {
    match value {
        Value::Null => Ok(RushVal::Null),
        Value::Bool(b) => Ok(RushVal::Bool(*b)),
        Value::Number(n) => {
            let f = n
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("non-finite JSON number `{n}`"))?;
            Ok(RushVal::Number(f))
        }
        Value::String(s) => Ok(RushVal::String(s.clone())),
        Value::Array(arr) => {
            let mut items = Vec::with_capacity(arr.len());
            for elem in arr {
                items.push(json_to_rush(elem)?);
            }
            Ok(RushVal::List(items))
        }
        Value::Object(map) => {
            let mut rec = BTreeMap::new();
            for (k, v) in map {
                rec.insert(k.clone(), json_to_rush(v)?);
            }
            Ok(RushVal::Record(rec))
        }
    }
}

pub(crate) fn rush_to_json(value: &RushVal<'_>) -> Result<Value, String> {
    match value {
        RushVal::Null => Ok(Value::Null),
        RushVal::Bool(b) => Ok(Value::Bool(*b)),
        RushVal::Number(n) | RushVal::Angle(n) => serde_json::Number::from_f64(*n)
            .map(Value::Number)
            .ok_or_else(|| format!("Rush returned non-finite number `{n}`")),
        RushVal::String(s) => Ok(Value::String(s.clone())),
        RushVal::Vector(vec) => {
            let mut arr = Vec::with_capacity(vec.len());
            for x in vec {
                let num = serde_json::Number::from_f64(*x)
                    .ok_or_else(|| format!("Rush vector contains non-finite `{x}`"))?;
                arr.push(Value::Number(num));
            }
            Ok(Value::Array(arr))
        }
        RushVal::List(items) | RushVal::Tuple(items) => {
            let mut arr = Vec::with_capacity(items.len());
            for item in items {
                arr.push(rush_to_json(item)?);
            }
            Ok(Value::Array(arr))
        }
        RushVal::Record(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k.clone(), rush_to_json(v)?);
            }
            Ok(Value::Object(out))
        }
        RushVal::Variant(tag, payload) => {
            let mut arr = Vec::with_capacity(payload.len());
            for item in payload {
                arr.push(rush_to_json(item)?);
            }
            Ok(json!({ "variant": tag, "values": arr }))
        }
        other => Err(format!(
            "Rush value cannot be serialized as JSON: {other:?}"
        )),
    }
}

fn format_rush_error(err: &rush::RuntimeError) -> String {
    if let Some(loc) = &err.location {
        format!("Rush error at {}:{}: {}", loc.line, loc.column, err.message)
    } else {
        format!("Rush error: {}", err.message)
    }
}

fn dedent_source(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let min_indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            line.bytes()
                .take_while(|b| *b == b' ' || *b == b'\t')
                .count()
        })
        .min()
        .unwrap_or(0);
    if min_indent == 0 {
        return raw.to_owned();
    }
    lines
        .into_iter()
        .map(|line| {
            if line.trim().is_empty() {
                ""
            } else {
                &line[min_indent..]
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
