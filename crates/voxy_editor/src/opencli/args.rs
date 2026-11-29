//! Deterministic CLI argument tokenizer, dot-path `--set` builder, and `@file` value expansion
//! for the unified `voxy` OpenCLI binary.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use voxy_mcp::base64_encode;

const MAX_ARG_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct ParsedFlags {
    pub positionals: Vec<String>,
    pub options: BTreeMap<String, Vec<String>>,
    pub switches: BTreeMap<String, bool>,
}

impl ParsedFlags {
    #[must_use]
    pub fn first_opt(&self, keys: &[&str]) -> Option<&str> {
        for k in keys {
            if let Some(vals) = self.options.get(*k)
                && let Some(last) = vals.last()
            {
                return Some(last.as_str());
            }
        }
        None
    }

    #[must_use]
    pub fn all_opts(&self, keys: &[&str]) -> Vec<&str> {
        let mut out = Vec::new();
        for k in keys {
            if let Some(vals) = self.options.get(*k) {
                out.extend(vals.iter().map(String::as_str));
            }
        }
        out
    }

    #[must_use]
    pub fn flag(&self, keys: &[&str]) -> bool {
        keys.iter()
            .any(|k| self.switches.get(*k).copied().unwrap_or(false))
    }
}

pub fn tokenize_flags(raw: &[String], boolean_flags: &[&str]) -> Result<ParsedFlags, String> {
    let mut parsed = ParsedFlags::default();
    let mut idx = 0usize;
    let mut force_pos = false;
    while idx < raw.len() {
        let tok = &raw[idx];
        if force_pos {
            parsed.positionals.push(tok.clone());
            idx += 1;
            continue;
        }
        if tok == "--" {
            force_pos = true;
            idx += 1;
            continue;
        }
        if let Some(rest) = tok.strip_prefix("--") {
            idx += 1;
            parse_long_flag(rest, raw, &mut idx, boolean_flags, &mut parsed)?;
            continue;
        }
        if tok.starts_with('-') && tok.len() == 2 && !tok.as_bytes()[1].is_ascii_digit() {
            let short = &tok[1..];
            idx += 1;
            if boolean_flags.contains(&short) {
                parsed.switches.insert(short.to_owned(), true);
            } else {
                let val = raw
                    .get(idx)
                    .ok_or_else(|| format!("flag `-{short}` requires a value"))?;
                idx += 1;
                parsed
                    .options
                    .entry(short.to_owned())
                    .or_default()
                    .push(val.clone());
            }
            continue;
        }
        parsed.positionals.push(tok.clone());
        idx += 1;
    }
    Ok(parsed)
}

fn parse_long_flag(
    rest: &str,
    raw: &[String],
    idx: &mut usize,
    boolean_flags: &[&str],
    parsed: &mut ParsedFlags,
) -> Result<(), String> {
    if let Some((k, v)) = rest.split_once('=') {
        if boolean_flags.contains(&k) {
            let b = parse_bool_literal(v)?;
            parsed.switches.insert(k.to_owned(), b);
        } else {
            parsed
                .options
                .entry(k.to_owned())
                .or_default()
                .push(v.to_owned());
        }
        return Ok(());
    }
    if let Some(stripped) = rest.strip_prefix("no-")
        && boolean_flags.contains(&stripped)
    {
        parsed.switches.insert(stripped.to_owned(), false);
        return Ok(());
    }
    if boolean_flags.contains(&rest) {
        parsed.switches.insert(rest.to_owned(), true);
        return Ok(());
    }
    let val = raw
        .get(*idx)
        .ok_or_else(|| format!("flag `--{rest}` requires a value"))?;
    *idx += 1;
    parsed
        .options
        .entry(rest.to_owned())
        .or_default()
        .push(val.clone());
    Ok(())
}

fn parse_bool_literal(raw: &str) -> Result<bool, String> {
    match raw.trim() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        other => Err(format!("expected boolean literal, got `{other}`")),
    }
}

pub fn expand_value_token(raw: &str) -> Result<Value, String> {
    if let Some(path) = raw.strip_prefix("@json:") {
        let text = read_bounded_utf8(Path::new(path))?;
        return serde_json::from_str(&text).map_err(|e| format!("invalid JSON in `{path}`: {e}"));
    }
    if let Some(path) = raw.strip_prefix("@base64:") {
        let bytes = read_bounded_bytes(Path::new(path))?;
        return Ok(Value::String(base64_encode(&bytes)));
    }
    if let Some(path) = raw.strip_prefix('@')
        && !path.is_empty()
    {
        let text = read_bounded_utf8(Path::new(path))?;
        return Ok(Value::String(text));
    }
    if let Ok(parsed) = serde_json::from_str::<Value>(raw) {
        return Ok(parsed);
    }
    Ok(Value::String(raw.to_owned()))
}

pub fn apply_dot_set(root: &mut Map<String, Value>, expr: &str) -> Result<(), String> {
    let (raw_key, raw_val) = expr
        .split_once('=')
        .ok_or_else(|| format!("`--set` expects `path=value`, got `{expr}`"))?;
    let path: Vec<&str> = raw_key
        .split('.')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if path.is_empty() {
        return Err(format!("empty key path in `--set {expr}`"));
    }
    let val = expand_value_token(raw_val)?;
    insert_at_path(root, &path, val)
}

fn insert_at_path(cur: &mut Map<String, Value>, segs: &[&str], val: Value) -> Result<(), String> {
    let head = segs[0];
    if segs.len() == 1 {
        cur.insert(head.to_owned(), val);
        return Ok(());
    }
    let entry = cur.entry(head.to_owned()).or_insert_with(|| json!({}));
    let Some(next_map) = entry.as_object_mut() else {
        return Err(format!("cannot traverse non-object field `{head}`"));
    };
    insert_at_path(next_map, &segs[1..], val)
}

pub fn read_bounded_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("stat `{}`: {e}", path.display()))?;
    if meta.len() > MAX_ARG_FILE_BYTES {
        return Err(format!(
            "file `{}` ({} bytes) exceeds limit {MAX_ARG_FILE_BYTES}",
            path.display(),
            meta.len()
        ));
    }
    fs::read(path).map_err(|e| format!("read `{}`: {e}", path.display()))
}

pub fn read_bounded_utf8(path: &Path) -> Result<String, String> {
    let bytes = read_bounded_bytes(path)?;
    String::from_utf8(bytes).map_err(|e| format!("`{}` is not valid UTF-8: {e}", path.display()))
}
