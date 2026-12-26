//! Versioned, quota-bounded extension contract.
//!
//! The host owns lifecycle, cancellation, command/event admission and
//! diagnostics. A transport-specific adapter (for example WASM) only needs to
//! forward calls; this module deliberately contains no code loading.
use crate::GameplayError;
use std::fmt;
use std::time::{Duration, Instant};
use voxy_core::CancelToken;

pub const EXTENSION_API_VERSION: u16 = 1;
pub const MAX_EXTENSION_NAME: usize = 128;
pub const MAX_EXTENSION_STRING: usize = 4096;
pub const MAX_EXTENSION_COMMANDS: usize = 128;
pub const MAX_EXTENSION_EVENTS: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionManifest {
    pub name: String,
    pub api_version: u16,
    pub max_step_micros: u32,
    pub max_memory_bytes: usize,
    pub max_commands: usize,
    pub max_events: usize,
}

impl ExtensionManifest {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.name.is_empty()
            && self.name.len() <= MAX_EXTENSION_NAME
            && self.api_version == EXTENSION_API_VERSION
            && self.max_memory_bytes > 0
            && self.max_commands > 0
            && self.max_commands <= MAX_EXTENSION_COMMANDS
            && self.max_events > 0
            && self.max_events <= MAX_EXTENSION_EVENTS
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExtensionCommand {
    SetFloat { key: String, value: f32 },
    Emit { topic: String, payload: String },
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionStatus {
    Ready,
    Started,
    Stopped,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionDiagnostic {
    pub code: &'static str,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionError {
    InvalidManifest,
    InvalidApiVersion,
    CommandQuota,
    EventQuota,
    MemoryQuota,
    StringQuota,
    TimeBudget,
    Cancelled,
    Failure(String),
}

impl fmt::Display for ExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "extension error: {self:?}")
    }
}
impl std::error::Error for ExtensionError {}

#[derive(Debug)]
pub struct ExtensionContext<'a> {
    pub dt: f64,
    cancel: &'a CancelToken,
    commands: Vec<ExtensionCommand>,
    events: Vec<String>,
    max_commands: usize,
    max_events: usize,
    max_memory: usize,
    memory: usize,
}
impl<'a> ExtensionContext<'a> {
    #[must_use]
    pub fn new(
        dt: f64,
        cancel: &'a CancelToken,
        max_commands: usize,
        max_events: usize,
        max_memory: usize,
    ) -> Self {
        Self {
            dt,
            cancel,
            commands: Vec::new(),
            events: Vec::new(),
            max_commands,
            max_events,
            max_memory,
            memory: 0,
        }
    }
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }
    /// # Errors
    /// Rejects cancellation, command quota or oversized strings.
    pub fn command(&mut self, command: ExtensionCommand) -> Result<(), ExtensionError> {
        if self.cancelled() {
            return Err(ExtensionError::Cancelled);
        }
        if self.commands.len() >= self.max_commands {
            return Err(ExtensionError::CommandQuota);
        }
        match &command {
            ExtensionCommand::SetFloat { key, .. } => {
                if key.len() > MAX_EXTENSION_STRING {
                    return Err(ExtensionError::StringQuota);
                }
            }
            ExtensionCommand::Emit { topic, payload } => {
                if topic.len() > MAX_EXTENSION_STRING || payload.len() > MAX_EXTENSION_STRING {
                    return Err(ExtensionError::StringQuota);
                }
            }
            ExtensionCommand::Stop => {}
        }
        self.commands.push(command);
        Ok(())
    }
    /// # Errors
    /// Rejects cancellation, event quota or oversized strings.
    pub fn event(&mut self, event: String) -> Result<(), ExtensionError> {
        if self.cancelled() {
            return Err(ExtensionError::Cancelled);
        }
        if self.events.len() >= self.max_events {
            return Err(ExtensionError::EventQuota);
        }
        if event.len() > MAX_EXTENSION_STRING {
            return Err(ExtensionError::StringQuota);
        }
        self.events.push(event);
        Ok(())
    }
    /// # Errors
    /// Rejects cancellation or memory quota overflow.
    pub fn charge_memory(&mut self, bytes: usize) -> Result<(), ExtensionError> {
        if self.cancelled() {
            return Err(ExtensionError::Cancelled);
        }
        let next = self
            .memory
            .checked_add(bytes)
            .ok_or(ExtensionError::MemoryQuota)?;
        if next > self.max_memory {
            return Err(ExtensionError::MemoryQuota);
        }
        self.memory = next;
        Ok(())
    }
    pub fn memory(&self) -> usize {
        self.memory
    }
    pub fn take_commands(&mut self) -> Vec<ExtensionCommand> {
        std::mem::take(&mut self.commands)
    }
    pub fn take_events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.events)
    }
}

pub trait Extension {
    /// # Errors
    /// Implementations report their own initialization failures.
    fn start(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError>;
    /// # Errors
    /// Implementations report their own tick failures.
    fn tick(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError>;
    /// # Errors
    /// Implementations report their own shutdown failures.
    fn stop(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError>;
}

#[derive(Debug)]
pub struct ExtensionHost<E: Extension> {
    extension: E,
    manifest: ExtensionManifest,
    status: ExtensionStatus,
    diagnostics: Vec<ExtensionDiagnostic>,
    commands: Vec<ExtensionCommand>,
    events: Vec<String>,
    memory: usize,
}
impl<E: Extension> ExtensionHost<E> {
    /// # Errors
    /// Rejects invalid manifests/API versions and extension start failures.
    pub fn new(
        extension: E,
        manifest: ExtensionManifest,
        cancel: &CancelToken,
    ) -> Result<Self, ExtensionError> {
        if !manifest.valid() {
            return Err(if manifest.api_version != EXTENSION_API_VERSION {
                ExtensionError::InvalidApiVersion
            } else {
                ExtensionError::InvalidManifest
            });
        }
        let mut host = Self {
            extension,
            manifest,
            status: ExtensionStatus::Ready,
            diagnostics: Vec::new(),
            commands: Vec::new(),
            events: Vec::new(),
            memory: 0,
        };
        let mut context = host.context(0.0, cancel);
        match host.extension.start(&mut context) {
            Ok(()) => {
                host.status = ExtensionStatus::Started;
                if let Err(error) = host.accept_context(&mut context) {
                    host.status = ExtensionStatus::Failed;
                    return Err(error);
                }
                Ok(host)
            }
            Err(error) => {
                host.status = ExtensionStatus::Failed;
                host.diagnostics.push(ExtensionDiagnostic {
                    code: "start",
                    message: error.to_string(),
                });
                Err(error)
            }
        }
    }
    fn context<'a>(&self, dt: f64, cancel: &'a CancelToken) -> ExtensionContext<'a> {
        ExtensionContext::new(
            dt,
            cancel,
            self.manifest.max_commands,
            self.manifest.max_events,
            self.manifest.max_memory_bytes.saturating_sub(self.memory),
        )
    }
    fn accept_context(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
        let commands = context.take_commands();
        let events = context.take_events();
        if self.commands.len() + commands.len() > self.manifest.max_commands {
            self.diagnostics.push(ExtensionDiagnostic {
                code: "command_queue",
                message: "pending command quota exceeded".into(),
            });
            return Err(ExtensionError::CommandQuota);
        }
        if self.events.len() + events.len() > self.manifest.max_events {
            self.diagnostics.push(ExtensionDiagnostic {
                code: "event_queue",
                message: "pending event quota exceeded".into(),
            });
            return Err(ExtensionError::EventQuota);
        }
        self.commands.extend(commands);
        self.events.extend(events);
        self.memory = self.memory.saturating_add(context.memory());
        Ok(())
    }
    /// # Errors
    /// Rejects a stopped/failed/cancelled host, cancellation, time budget,
    /// extension failure or quota failures.
    pub fn tick(
        &mut self,
        dt: f64,
        cancel: &CancelToken,
    ) -> Result<&[ExtensionCommand], ExtensionError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err(ExtensionError::Failure("invalid dt".into()));
        }
        if self.status != ExtensionStatus::Started {
            return Err(ExtensionError::Failure("extension is not started".into()));
        }
        if cancel.is_cancelled() {
            self.status = ExtensionStatus::Cancelled;
            self.diagnostics.push(ExtensionDiagnostic {
                code: "cancel",
                message: "cancelled before tick".into(),
            });
            return Err(ExtensionError::Cancelled);
        }
        let mut context = self.context(dt, cancel);
        let started = Instant::now();
        let result = self.extension.tick(&mut context);
        let elapsed = started.elapsed();
        if result.is_ok()
            && elapsed > Duration::from_micros(u64::from(self.manifest.max_step_micros))
        {
            self.status = ExtensionStatus::Failed;
            self.diagnostics.push(ExtensionDiagnostic {
                code: "time",
                message: format!("tick exceeded {} us", self.manifest.max_step_micros),
            });
            return Err(ExtensionError::TimeBudget);
        }
        match result {
            Ok(()) => {
                if let Err(error) = self.accept_context(&mut context) {
                    self.status = ExtensionStatus::Failed;
                    return Err(error);
                }
                Ok(&self.commands)
            }
            Err(error) => {
                self.status = if error == ExtensionError::Cancelled {
                    ExtensionStatus::Cancelled
                } else {
                    ExtensionStatus::Failed
                };
                self.diagnostics.push(ExtensionDiagnostic {
                    code: "tick",
                    message: error.to_string(),
                });
                Err(error)
            }
        }
    }
    /// Drains admitted commands; the host keeps its own queue bounded by the
    /// manifest because each tick is bounded.
    pub fn memory(&self) -> usize {
        self.memory
    }
    pub fn take_commands(&mut self) -> Vec<ExtensionCommand> {
        std::mem::take(&mut self.commands)
    }
    pub fn take_events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.events)
    }
    #[must_use]
    pub fn status(&self) -> &ExtensionStatus {
        &self.status
    }
    #[must_use]
    pub fn diagnostics(&self) -> &[ExtensionDiagnostic] {
        &self.diagnostics
    }
    #[must_use]
    pub fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }
    /// # Errors
    /// Reports extension shutdown failure.
    pub fn stop(&mut self, cancel: &CancelToken) -> Result<(), ExtensionError> {
        if self.status != ExtensionStatus::Started {
            return Ok(());
        }
        let mut context = self.context(0.0, cancel);
        match self.extension.stop(&mut context) {
            Ok(()) => {
                if let Err(error) = self.accept_context(&mut context) {
                    self.status = ExtensionStatus::Failed;
                    return Err(error);
                }
                self.status = ExtensionStatus::Stopped;
                Ok(())
            }
            Err(error) => {
                self.status = ExtensionStatus::Failed;
                self.diagnostics.push(ExtensionDiagnostic {
                    code: "stop",
                    message: error.to_string(),
                });
                Err(error)
            }
        }
    }
}

/// # Errors
/// Reports the gameplay-level descriptor rejection.
pub fn validate_manifest(manifest: &ExtensionManifest) -> Result<(), GameplayError> {
    if manifest.valid() {
        Ok(())
    } else {
        Err("invalid extension manifest".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counter {
        ticks: u32,
        sleep: Duration,
    }
    impl Extension for Counter {
        fn start(&mut self, _context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
            Ok(())
        }
        fn tick(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
            self.ticks += 1;
            std::thread::sleep(self.sleep);
            context.command(ExtensionCommand::SetFloat {
                key: "ticks".into(),
                value: self.ticks as f32,
            })?;
            context.event(format!("tick {}", self.ticks))
        }
        fn stop(&mut self, _context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
            Ok(())
        }
    }

    fn base_manifest() -> ExtensionManifest {
        ExtensionManifest {
            name: "counter".into(),
            api_version: EXTENSION_API_VERSION,
            max_step_micros: 50_000,
            max_memory_bytes: 1024,
            max_commands: 2,
            max_events: 2,
        }
    }

    #[test]
    fn lifecycle_commands_and_events_are_bounded() {
        let cancel = CancelToken::new();
        let mut host = ExtensionHost::new(
            Counter {
                ticks: 0,
                sleep: Duration::ZERO,
            },
            base_manifest(),
            &cancel,
        )
        .unwrap();
        assert_eq!(host.status(), &ExtensionStatus::Started);
        host.tick(1.0 / 60.0, &cancel).unwrap();
        assert_eq!(host.take_commands().len(), 1);
        assert_eq!(host.take_events().len(), 1);
        host.tick(1.0 / 60.0, &cancel).unwrap();
        host.stop(&cancel).unwrap();
        assert_eq!(host.status(), &ExtensionStatus::Stopped);
    }

    #[test]
    fn invalid_api_version_is_rejected_before_start() {
        let cancel = CancelToken::new();
        let mut manifest = base_manifest();
        manifest.api_version += 1;
        assert_eq!(
            ExtensionHost::new(
                Counter {
                    ticks: 0,
                    sleep: Duration::ZERO
                },
                manifest,
                &cancel
            )
            .err(),
            Some(ExtensionError::InvalidApiVersion)
        );
    }

    #[test]
    fn cancellation_and_time_budget_are_enforced() {
        let cancel = CancelToken::new();
        let mut host = ExtensionHost::new(
            Counter {
                ticks: 0,
                sleep: Duration::from_millis(5),
            },
            base_manifest(),
            &cancel,
        )
        .unwrap();
        cancel.cancel();
        assert_eq!(host.tick(0.0, &cancel), Err(ExtensionError::Cancelled));
        assert_eq!(host.status(), &ExtensionStatus::Cancelled);
        let cancel = CancelToken::new();
        let mut slow = base_manifest();
        slow.max_step_micros = 1;
        let mut host = ExtensionHost::new(
            Counter {
                ticks: 0,
                sleep: Duration::from_millis(5),
            },
            slow,
            &cancel,
        )
        .unwrap();
        assert_eq!(host.tick(0.0, &cancel), Err(ExtensionError::TimeBudget));
        assert_eq!(host.status(), &ExtensionStatus::Failed);
    }

    #[test]
    fn memory_quota_is_charged_by_the_context() {
        let cancel = CancelToken::new();
        let mut context = ExtensionContext::new(0.0, &cancel, 2, 2, 8);
        assert_eq!(context.charge_memory(4), Ok(()));
        assert_eq!(context.charge_memory(5), Err(ExtensionError::MemoryQuota));
    }

    #[test]
    fn undrained_command_and_memory_quotas_are_enforced_across_ticks() {
        struct Flood;
        impl Extension for Flood {
            fn start(&mut self, _context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
                Ok(())
            }
            fn tick(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
                context.charge_memory(600)?;
                context.command(ExtensionCommand::Stop)
            }
            fn stop(&mut self, _context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
                Ok(())
            }
        }
        let cancel = CancelToken::new();
        let mut large = base_manifest();
        large.max_memory_bytes = 4096;
        large.max_commands = 1;
        let mut host = ExtensionHost::new(Flood, large, &cancel).unwrap();
        host.tick(0.0, &cancel).unwrap();
        assert_eq!(host.tick(0.0, &cancel), Err(ExtensionError::CommandQuota));
        assert_eq!(host.status(), &ExtensionStatus::Failed);
        let cancel = CancelToken::new();
        let mut small = base_manifest();
        small.max_memory_bytes = 1000;
        let mut host = ExtensionHost::new(Flood, small, &cancel).unwrap();
        assert!(host.tick(0.0, &cancel).is_ok());
        assert_eq!(host.tick(0.0, &cancel), Err(ExtensionError::MemoryQuota));
    }

    #[test]
    fn manifest_validation_rejects_oversized_limits() {
        let mut manifest = base_manifest();
        assert!(validate_manifest(&manifest).is_ok());
        manifest.max_commands = MAX_EXTENSION_COMMANDS + 1;
        assert!(validate_manifest(&manifest).is_err());
        manifest = base_manifest();
        manifest.max_step_micros = 0;
        assert!(validate_manifest(&manifest).is_ok());
        manifest.name.clear();
        assert!(validate_manifest(&manifest).is_err());
    }
}
