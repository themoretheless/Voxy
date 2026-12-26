//! Watchpoints, bounded memory/expression inspection and the crate-level
//! debugger snapshot model. All text that reaches the UI passes through the
//! same character/byte limits as the rest of the debugger.
use super::{MAX_TEXT_CHARS, bound_text};

pub(crate) const MAX_WATCHPOINTS: usize = 8;
pub(crate) const MAX_MEMORY_BYTES: usize = 64;
pub(crate) const MEMORY_UI_BYTES: usize = 32;
pub(crate) const MAX_CONDITION_CHARS: usize = 160;
pub(crate) const MAX_EXPRESSION_CHARS: usize = 200;
pub(crate) const MAX_WATCH_TARGET_CHARS: usize = 160;
pub(crate) const MAX_CAPTURE_TEXT: usize = 240;
pub(crate) const WATCH_SIZES: [u8; 4] = [1, 2, 4, 8];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Watchpoint {
    pub id: u64,
    pub target: String,
    pub size: u8,
}

impl Watchpoint {
    pub(crate) fn label(&self) -> String {
        format!("{} ({} B)", bound_text(&self.target, 80), self.size)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct MemoryDump {
    pub address: u64,
    pub bytes: Vec<u8>,
}

impl MemoryDump {
    /// Bounded hex/ASCII rendering: `16` bytes per line with readable ASCII.
    pub(crate) fn lines(&self, per_line: usize) -> Vec<String> {
        let per_line = per_line.clamp(1, 32);
        let mut lines = Vec::new();
        for (index, chunk) in self.bytes.chunks(per_line).enumerate() {
            let address = self.address.saturating_add((index * per_line) as u64);
            let hex = chunk
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<Vec<_>>()
                .join(" ");
            let ascii = chunk
                .iter()
                .map(|byte| {
                    if byte.is_ascii_graphic() || *byte == b' ' {
                        char::from(*byte)
                    } else {
                        '.'
                    }
                })
                .collect::<String>();
            lines.push(format!("0x{address:016x}: {hex:<47}  |{ascii}|"));
        }
        if lines.is_empty() {
            lines.push(format!("0x{:016x}: (no bytes)", self.address));
        }
        lines
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct InspectValue {
    pub type_name: String,
    pub value: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InspectResult {
    Value {
        expression: String,
        value: InspectValue,
    },
    Memory {
        target: String,
        dump: MemoryDump,
    },
}

impl InspectResult {
    pub(crate) fn lines(&self) -> Vec<String> {
        match self {
            Self::Value { expression, value } => {
                let type_name = if value.type_name.is_empty() {
                    String::new()
                } else {
                    format!(": {}", bound_text(&value.type_name, MAX_TEXT_CHARS))
                };
                vec![format!(
                    "{} → {}{}",
                    bound_text(expression, MAX_TEXT_CHARS),
                    bound_text(&value.value, MAX_TEXT_CHARS),
                    type_name
                )]
            }
            Self::Memory { target, dump } => {
                let mut lines = vec![format!(
                    "{} @ 0x{:016x} ({} B)",
                    bound_text(target, MAX_TEXT_CHARS),
                    dump.address,
                    dump.bytes.len()
                )];
                lines.extend(dump.lines(16));
                lines
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Notice {
    pub message: String,
    /// Set when an optimistic watchpoint registration failed; the UI rolls it
    /// back instead of showing a watchpoint that the backend does not have.
    pub watchpoint: Option<u64>,
}

/// Bounded single-line expression/target validation shared by conditions,
/// watchpoints and inspection inputs.
fn validate_line(text: &str, max_chars: usize, what: &str) -> Result<String, String> {
    if text.chars().any(char::is_control) {
        return Err(format!(
            "{what} must be a single line without control characters."
        ));
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format!("{what} cannot be empty."));
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!(
            "{what} is too long (at most {max_chars} characters)."
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_condition(text: Option<&str>) -> Result<Option<String>, String> {
    let Some(text) = text else {
        return Ok(None);
    };
    if text.chars().any(char::is_control) {
        return Err(
            "Breakpoint condition must be a single line without control characters.".into(),
        );
    }
    if text.trim().is_empty() {
        return Ok(None);
    }
    validate_line(text, MAX_CONDITION_CHARS, "Breakpoint condition").map(Some)
}

pub(crate) fn validate_watch_target(target: &str) -> Result<String, String> {
    validate_line(target, MAX_WATCH_TARGET_CHARS, "Watchpoint target")
}

pub(crate) fn validate_watch_size(size: u8) -> Result<u8, String> {
    if WATCH_SIZES.contains(&size) {
        Ok(size)
    } else {
        Err("Watchpoint size must be 1, 2, 4 or 8 bytes.".into())
    }
}

pub(crate) fn validate_expression(expression: &str) -> Result<String, String> {
    validate_line(expression, MAX_EXPRESSION_CHARS, "Expression")
}

pub(crate) fn validate_memory_target(target: &str) -> Result<String, String> {
    validate_line(target, MAX_WATCH_TARGET_CHARS, "Memory target")
}

pub(crate) fn validate_memory_bytes(bytes: usize) -> Result<usize, String> {
    if (1..=MAX_MEMORY_BYTES).contains(&bytes) {
        Ok(bytes)
    } else {
        Err(format!(
            "Memory read must be between 1 and {MAX_MEMORY_BYTES} bytes."
        ))
    }
}

/// Formats the little-endian integer at a watchpoint's address plus its hex
/// representation, for example `25 (0x19)`.
#[cfg(test)]
pub(crate) fn format_watch_value(bytes: &[u8], size: u8) -> String {
    let size = usize::from(size);
    if bytes.is_empty() || size == 0 || size > 8 {
        return bound_text(
            &bytes
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(" "),
            MAX_TEXT_CHARS,
        );
    }
    let usable = bytes.len().min(size);
    let mut raw = [0u8; 8];
    raw[..usable].copy_from_slice(&bytes[..usable]);
    let value = u64::from_le_bytes(raw);
    format!("{value} (0x{value:x})")
}

/// Crate-level read-only snapshot of the debugger for scriptable callers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "crate-level scriptable debugger API; exercised by tests and available to crate callers"
    )
)]
pub(crate) struct DebuggerSnapshot {
    pub state: String,
    pub running: bool,
    pub stopped: bool,
    pub starting: bool,
    pub stopping: bool,
    pub location: Option<String>,
    pub reason: Option<String>,
    pub threads: Vec<DebuggerThread>,
    pub frames: Vec<DebuggerFrame>,
    pub locals: Vec<String>,
    pub breakpoints: Vec<DebuggerBreakpoint>,
    pub watchpoints: Vec<DebuggerWatchpoint>,
    pub stdout: String,
    pub stderr: String,
    pub notice: Option<String>,
    pub inspect: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "crate-level scriptable debugger API; exercised by tests and available to crate callers"
    )
)]
pub(crate) struct DebuggerThread {
    pub id: u32,
    pub name: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "crate-level scriptable debugger API; exercised by tests and available to crate callers"
    )
)]
pub(crate) struct DebuggerFrame {
    pub index: usize,
    pub location: String,
    pub function: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "crate-level scriptable debugger API; exercised by tests and available to crate callers"
    )
)]
pub(crate) struct DebuggerBreakpoint {
    pub id: u64,
    pub spec: String,
    pub condition: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "crate-level scriptable debugger API; exercised by tests and available to crate callers"
    )
)]
pub(crate) struct DebuggerWatchpoint {
    pub id: u64,
    pub target: String,
    pub size: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_validation_trims_bounds_and_rejects_controls() {
        assert_eq!(validate_condition(None).unwrap(), None);
        assert_eq!(validate_condition(Some("   ")).unwrap(), None);
        assert_eq!(
            validate_condition(Some(" a > 2 ")).unwrap(),
            Some("a > 2".into())
        );
        let long = "x".repeat(MAX_CONDITION_CHARS + 1);
        assert!(
            validate_condition(Some(&long))
                .unwrap_err()
                .contains("too long")
        );
        assert!(
            validate_condition(Some("a > 2\nnext"))
                .unwrap_err()
                .contains("single line")
        );
        assert!(
            validate_condition(Some("a\u{0}>2"))
                .unwrap_err()
                .contains("control")
        );
        assert_eq!(
            validate_condition(Some(&"x".repeat(MAX_CONDITION_CHARS))).unwrap(),
            Some("x".repeat(MAX_CONDITION_CHARS))
        );
    }

    #[test]
    fn watchpoint_and_memory_validation_bounds_values() {
        for size in [1u8, 2, 4, 8] {
            assert_eq!(validate_watch_size(size).unwrap(), size);
        }
        for size in [0u8, 3, 5, 16] {
            assert!(validate_watch_size(size).is_err());
        }
        assert_eq!(validate_watch_target("  &total ").unwrap(), "&total");
        assert!(validate_watch_target("   ").is_err());
        assert!(validate_watch_target("a\nb").is_err());
        assert!(validate_watch_target(&"x".repeat(MAX_WATCH_TARGET_CHARS + 1)).is_err());
        assert_eq!(validate_memory_bytes(1).unwrap(), 1);
        assert_eq!(
            validate_memory_bytes(MAX_MEMORY_BYTES).unwrap(),
            MAX_MEMORY_BYTES
        );
        assert!(validate_memory_bytes(0).is_err());
        assert!(validate_memory_bytes(MAX_MEMORY_BYTES + 1).is_err());
        assert_eq!(validate_expression(" a + 1 ").unwrap(), "a + 1");
        assert!(validate_expression("").is_err());
    }

    #[test]
    fn watch_value_and_memory_rendering_are_bounded_and_readable() {
        assert_eq!(format_watch_value(&[0x19, 0, 0, 0], 4), "25 (0x19)");
        assert_eq!(
            format_watch_value(&[0xff, 0xff, 0xff, 0xff], 4),
            "4294967295 (0xffffffff)"
        );
        assert_eq!(format_watch_value(&[7], 1), "7 (0x7)");
        assert_eq!(format_watch_value(&[0x34, 0x12], 2), "4660 (0x1234)");
        assert_eq!(format_watch_value(&[1, 0, 0, 0, 0, 0, 0, 0], 8), "1 (0x1)");
        assert_eq!(format_watch_value(&[], 4), "");

        let dump = MemoryDump {
            address: 0x1000,
            bytes: b"Hi\x00\xff!".to_vec(),
        };
        let lines = dump.lines(16);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("0x0000000000001000: 48 69 00 ff 21"));
        assert!(lines[0].ends_with("|Hi..!|"));
        let long = MemoryDump {
            address: 0,
            bytes: (0..40).collect(),
        };
        let lines = long.lines(16);
        assert_eq!(lines.len(), 3);
        for line in &lines {
            assert!(line.len() < 120);
        }
        assert!(MemoryDump::default().lines(16)[0].contains("(no bytes)"));
    }

    #[test]
    fn inspect_results_render_bounded_lines() {
        let value = InspectResult::Value {
            expression: "a + 1".into(),
            value: InspectValue {
                type_name: "int".into(),
                value: "6".into(),
            },
        };
        assert_eq!(value.lines(), vec!["a + 1 → 6: int".to_owned()]);
        let memory = InspectResult::Memory {
            target: "&a".into(),
            dump: MemoryDump {
                address: 8,
                bytes: vec![1, 2],
            },
        };
        let lines = memory.lines();
        assert!(lines[0].contains("&a @ 0x0000000000000008 (2 B)"));
        assert!(lines[1].contains("01 02"));
    }
}
