//! WebAssembly extension preflight.
//!
//! `validate_wasm_module` preflights a core module and [`WasmExtension`] runs
//! it in an embedded wasmi store with fuel, memory, string and command quotas.
use crate::ExtensionError;
use wasmi::{
    Caller, Config, Engine, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TypedFunc,
};
use wasmparser::{Encoding, Parser, Payload};

pub const MAX_WASM_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_WASM_FUNCTIONS: u32 = 256;
pub const MAX_WASM_MEMORY_PAGES: u64 = 256;
pub const MAX_WASM_GLOBALS: u32 = 64;
pub const MAX_WASM_EXPORTS: u32 = 64;
pub const MAX_WASM_CODE_BYTES: usize = 512 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WasmModuleSummary {
    pub functions: u32,
    pub globals: u32,
    pub exports: u32,
    pub memory_pages: u64,
    pub code_bytes: usize,
}

/// Parses and validates the extension module preflight.
/// # Errors
/// Rejects oversized input, components, imports, tables, memory64/shared
/// memory, oversized memory/code/functions/globals/exports and malformed bytes.
pub fn validate_wasm_module(bytes: &[u8]) -> Result<WasmModuleSummary, ExtensionError> {
    if bytes.len() > MAX_WASM_BYTES || bytes.len() < 8 {
        return Err(ExtensionError::InvalidManifest);
    }
    let mut summary = WasmModuleSummary::default();
    let mut memory_count = 0_u32;
    for payload in Parser::new(0).parse_all(bytes) {
        let payload =
            payload.map_err(|error| ExtensionError::Failure(format!("wasm parse: {error}")))?;
        match payload {
            Payload::Version { encoding, .. } => {
                if encoding != Encoding::Module {
                    return Err(ExtensionError::InvalidManifest);
                }
            }
            Payload::ImportSection(reader) => {
                for import in reader {
                    let import = import.map_err(|error| {
                        ExtensionError::Failure(format!("wasm import: {error}"))
                    })?;
                    if import.module != "voxy"
                        || !matches!(import.name, "emit" | "set_float" | "stop")
                    {
                        return Err(ExtensionError::InvalidManifest);
                    }
                }
            }
            Payload::TableSection(reader) => {
                if reader.count() > 0 {
                    return Err(ExtensionError::InvalidManifest);
                }
            }
            Payload::MemorySection(reader) => {
                for memory in reader {
                    let memory = memory.map_err(|error| {
                        ExtensionError::Failure(format!("wasm memory: {error}"))
                    })?;
                    memory_count += 1;
                    if memory_count > 1
                        || memory.memory64
                        || memory.shared
                        || memory.initial > MAX_WASM_MEMORY_PAGES
                        || memory
                            .maximum
                            .is_some_and(|max| max > MAX_WASM_MEMORY_PAGES)
                    {
                        return Err(ExtensionError::MemoryQuota);
                    }
                    summary.memory_pages = memory.initial;
                }
            }
            Payload::GlobalSection(reader) => {
                summary.globals = reader.count();
                if summary.globals > MAX_WASM_GLOBALS {
                    return Err(ExtensionError::MemoryQuota);
                }
            }
            Payload::ExportSection(reader) => {
                summary.exports = reader.count();
                if summary.exports > MAX_WASM_EXPORTS {
                    return Err(ExtensionError::InvalidManifest);
                }
            }
            Payload::FunctionSection(reader) => {
                summary.functions = reader.count();
                if summary.functions > MAX_WASM_FUNCTIONS {
                    return Err(ExtensionError::MemoryQuota);
                }
            }
            Payload::CodeSectionStart { count, .. } => {
                if count > MAX_WASM_FUNCTIONS {
                    return Err(ExtensionError::MemoryQuota);
                }
            }
            Payload::CodeSectionEntry(body) => {
                summary.code_bytes = summary
                    .code_bytes
                    .saturating_add(body.get_binary_reader().range().len());
                if summary.code_bytes > MAX_WASM_CODE_BYTES {
                    return Err(ExtensionError::MemoryQuota);
                }
            }
            _ => {}
        }
    }
    Ok(summary)
}

/// Adapter that exposes a sandboxed WebAssembly module through the existing
/// versioned [`crate::Extension`] lifecycle.
#[derive(Debug)]
pub struct WasmExtensionAdapter {
    extension: WasmExtension,
}

impl WasmExtensionAdapter {
    /// # Errors
    /// Propagates module validation, instantiation and start failures.
    pub fn new(bytes: &[u8], config: WasmExtensionConfig) -> Result<Self, ExtensionError> {
        Ok(Self {
            extension: WasmExtension::new(bytes, config)?,
        })
    }

    fn forward(
        context: &mut crate::ExtensionContext<'_>,
        frame: WasmFrame,
    ) -> Result<(), ExtensionError> {
        for command in frame.commands {
            context.command(command)?;
        }
        for event in frame.events {
            context.event(event)?;
        }
        Ok(())
    }
}

impl crate::Extension for WasmExtensionAdapter {
    fn start(&mut self, context: &mut crate::ExtensionContext<'_>) -> Result<(), ExtensionError> {
        if context.cancelled() {
            return Err(ExtensionError::Cancelled);
        }
        if let Some(pages) = self.extension.memory_pages() {
            context.charge_memory(usize::try_from(pages).unwrap_or(usize::MAX) * 65_536)?;
        }
        let frame = self.extension.start()?;
        Self::forward(context, frame)
    }

    fn tick(&mut self, context: &mut crate::ExtensionContext<'_>) -> Result<(), ExtensionError> {
        if context.cancelled() {
            return Err(ExtensionError::Cancelled);
        }
        let frame = self.extension.tick(context.dt as f32)?;
        Self::forward(context, frame)
    }

    fn stop(&mut self, context: &mut crate::ExtensionContext<'_>) -> Result<(), ExtensionError> {
        let frame = self.extension.stop()?;
        Self::forward(context, frame)
    }
}

/// Bounded host capability configuration for the embedded WebAssembly runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WasmExtensionConfig {
    pub max_fuel_per_tick: u64,
    pub max_memory_bytes: usize,
    pub max_commands: usize,
    pub max_events: usize,
    pub max_string_bytes: usize,
}

impl Default for WasmExtensionConfig {
    fn default() -> Self {
        Self {
            max_fuel_per_tick: 10_000_000,
            max_memory_bytes: 16 * 1024 * 1024,
            max_commands: 128,
            max_events: 128,
            max_string_bytes: 4096,
        }
    }
}

impl WasmExtensionConfig {
    /// # Errors
    /// Rejects zero/oversized quotas.
    pub fn validate(&self) -> Result<(), ExtensionError> {
        if self.max_fuel_per_tick == 0
            || self.max_fuel_per_tick > 1_000_000_000
            || self.max_memory_bytes == 0
            || self.max_memory_bytes > MAX_WASM_MEMORY_PAGES as usize * 65_536
            || self.max_commands == 0
            || self.max_commands > 65_536
            || self.max_events == 0
            || self.max_events > 65_536
            || self.max_string_bytes == 0
            || self.max_string_bytes > 65_536
        {
            return Err(ExtensionError::InvalidManifest);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WasmFrame {
    pub commands: Vec<crate::ExtensionCommand>,
    pub events: Vec<String>,
}

#[derive(Debug)]
struct HostState {
    limits: StoreLimits,
    commands: Vec<crate::ExtensionCommand>,
    events: Vec<String>,
    max_commands: usize,
    max_string_bytes: usize,
}

/// Instantiated sandboxed WebAssembly extension.
pub struct WasmExtension {
    store: Store<HostState>,
    memory: Option<Memory>,
    start: Option<TypedFunc<(), ()>>,
    tick: TypedFunc<f32, ()>,
    stop: Option<TypedFunc<(), ()>>,
    max_fuel: u64,
}

impl std::fmt::Debug for WasmExtension {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("WasmExtension")
    }
}

impl WasmExtension {
    /// Validates and instantiates a module against bounded host functions
    /// `voxy.emit`, `voxy.set_float` and `voxy.stop`.
    /// # Errors
    /// Rejects invalid config/preflight, instantiation/start traps and imports.
    pub fn new(bytes: &[u8], config: WasmExtensionConfig) -> Result<Self, ExtensionError> {
        config.validate()?;
        validate_wasm_module(bytes)?;
        let mut wasmi_config = Config::default();
        wasmi_config.consume_fuel(true);
        let engine = Engine::new(&wasmi_config);
        let module = Module::new(&engine, bytes)
            .map_err(|error| ExtensionError::Failure(error.to_string()))?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(config.max_memory_bytes)
            .build();
        let state = HostState {
            limits,
            commands: Vec::new(),
            events: Vec::new(),
            max_commands: config.max_commands,
            max_string_bytes: config.max_string_bytes,
        };
        let mut store = Store::new(&engine, state);
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(config.max_fuel_per_tick)
            .map_err(|error| ExtensionError::Failure(error.to_string()))?;
        let mut linker = Linker::<HostState>::new(&engine);
        linker
            .func_wrap(
                "voxy",
                "emit",
                |mut caller: Caller<'_, HostState>,
                 topic_ptr: i32,
                 topic_len: i32,
                 payload_ptr: i32,
                 payload_len: i32| {
                    let topic = read_host_string(&caller, topic_ptr, topic_len)?;
                    let payload = read_host_string(&caller, payload_ptr, payload_len)?;
                    let state = caller.data_mut();
                    if state.commands.len() >= state.max_commands {
                        return Err(wasmi::Error::new("command quota"));
                    }
                    state
                        .commands
                        .push(crate::ExtensionCommand::Emit { topic, payload });
                    Ok(())
                },
            )
            .map_err(|error| ExtensionError::Failure(error.to_string()))?;
        let _ = linker.func_wrap(
            "voxy",
            "set_float",
            |mut caller: Caller<'_, HostState>, key_ptr: i32, key_len: i32, value: f32| {
                if !value.is_finite() {
                    return Err(wasmi::Error::new("non-finite float"));
                }
                let key = read_host_string(&caller, key_ptr, key_len)?;
                let state = caller.data_mut();
                if state.commands.len() >= state.max_commands {
                    return Err(wasmi::Error::new("command quota"));
                }
                state
                    .commands
                    .push(crate::ExtensionCommand::SetFloat { key, value });
                Ok(())
            },
        );
        if linker
            .func_wrap("voxy", "stop", |mut caller: Caller<'_, HostState>| {
                let state = caller.data_mut();
                state.commands.push(crate::ExtensionCommand::Stop);
            })
            .is_err()
        {
            return Err(ExtensionError::Failure("linker setup".into()));
        }
        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|error| ExtensionError::Failure(error.to_string()))?
            .start(&mut store)
            .map_err(|error| ExtensionError::Failure(error.to_string()))?;
        let memory = instance
            .get_export(&store, "memory")
            .and_then(wasmi::Extern::into_memory);
        let start = instance.get_typed_func::<(), ()>(&store, "start").ok();
        let tick = instance
            .get_typed_func::<f32, ()>(&store, "tick")
            .map_err(|error| ExtensionError::Failure(error.to_string()))?;
        let stop = instance.get_typed_func::<(), ()>(&store, "stop").ok();
        Ok(Self {
            store,
            memory,
            start,
            tick,
            stop,
            max_fuel: config.max_fuel_per_tick,
        })
    }

    /// Current linear-memory size in 64 KiB pages, when the module exports
    /// `memory`.
    #[must_use]
    pub fn memory_pages(&self) -> Option<u64> {
        self.memory.as_ref().map(|memory| memory.size(&self.store))
    }

    /// Runs the optional `start` export.
    /// # Errors
    /// Reports traps and admission setup failures.
    pub fn start(&mut self) -> Result<WasmFrame, ExtensionError> {
        let Some(start) = self.start else {
            return Ok(WasmFrame::default());
        };
        self.reset_frame()?;
        start
            .call(&mut self.store, ())
            .map_err(|error| map_wasm_error(&error))?;
        Ok(self.take_frame())
    }

    /// Runs one `tick(f32)` export with a fresh fuel budget.
    /// # Errors
    /// Reports traps, out-of-fuel deadlines and host quota traps.
    pub fn tick(&mut self, dt: f32) -> Result<WasmFrame, ExtensionError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err(ExtensionError::InvalidManifest);
        }
        self.reset_frame()?;
        self.store
            .set_fuel(self.max_fuel)
            .map_err(|error| ExtensionError::Failure(error.to_string()))?;
        self.tick
            .call(&mut self.store, dt)
            .map_err(|error| map_wasm_error(&error))?;
        Ok(self.take_frame())
    }

    /// Runs the optional `stop` export and returns the final frame.
    /// # Errors
    /// Reports traps and admission setup failures.
    pub fn stop(&mut self) -> Result<WasmFrame, ExtensionError> {
        let Some(stop) = self.stop else {
            return Ok(WasmFrame::default());
        };
        self.reset_frame()?;
        stop.call(&mut self.store, ())
            .map_err(|error| map_wasm_error(&error))?;
        Ok(self.take_frame())
    }

    fn reset_frame(&mut self) -> Result<(), ExtensionError> {
        let state = self.store.data_mut();
        state.commands.clear();
        state.events.clear();
        Ok(())
    }

    fn take_frame(&mut self) -> WasmFrame {
        let state = self.store.data_mut();
        WasmFrame {
            commands: std::mem::take(&mut state.commands),
            events: std::mem::take(&mut state.events),
        }
    }
}

fn read_host_string(
    caller: &Caller<'_, HostState>,
    pointer: i32,
    length: i32,
) -> Result<String, wasmi::Error> {
    let length = usize::try_from(length).map_err(|_| wasmi::Error::new("negative length"))?;
    let pointer = usize::try_from(pointer).map_err(|_| wasmi::Error::new("negative pointer"))?;
    if length > caller.data().max_string_bytes {
        return Err(wasmi::Error::new("string quota"));
    }
    let memory = caller
        .get_export("memory")
        .and_then(wasmi::Extern::into_memory)
        .ok_or_else(|| wasmi::Error::new("missing memory export"))?;
    let mut bytes = vec![0_u8; length];
    memory
        .read(caller, pointer, &mut bytes)
        .map_err(|_| wasmi::Error::new("memory read"))?;
    String::from_utf8(bytes).map_err(|_| wasmi::Error::new("utf-8"))
}

fn map_wasm_error(error: &wasmi::Error) -> ExtensionError {
    let text = error.to_string();
    if text.contains("fuel") {
        ExtensionError::TimeBudget
    } else if text.contains("command quota") {
        ExtensionError::CommandQuota
    } else if text.contains("string quota") {
        ExtensionError::StringQuota
    } else {
        ExtensionError::Failure(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(id: u8, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![id];
        let mut length = payload.len();
        loop {
            let mut byte = u8::try_from(length & 0x7f).unwrap_or(0x7f);
            length >>= 7;
            if length != 0 {
                byte |= 0x80;
            }
            bytes.push(byte);
            if length == 0 {
                break;
            }
        }
        bytes.extend_from_slice(payload);
        bytes
    }

    fn module_with_sections(sections: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = b"\0asm\x01\0\0\0".to_vec();
        for section in sections {
            bytes.extend_from_slice(section);
        }
        bytes
    }

    fn memory(initial: u64) -> Vec<u8> {
        let mut payload = vec![1, 0];
        let mut value = initial;
        loop {
            let mut byte = u8::try_from(value & 0x7f).unwrap_or(0x7f);
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            payload.push(byte);
            if value == 0 {
                break;
            }
        }
        section(5, &payload)
    }

    #[test]
    fn minimal_module_and_bounded_memory_are_accepted() {
        let minimal = module_with_sections(&[]);
        assert_eq!(
            validate_wasm_module(&minimal).unwrap(),
            WasmModuleSummary::default()
        );
        let bounded = module_with_sections(&[memory(1)]);
        assert_eq!(validate_wasm_module(&bounded).unwrap().memory_pages, 1);
    }

    fn host_module() -> Vec<u8> {
        wat::parse_str(
            r#"
            (module
              (import "voxy" "emit" (func $emit (param i32 i32 i32 i32)))
              (import "voxy" "set_float" (func $set (param i32 i32 f32)))
              (memory (export "memory") 1)
              (data (i32.const 0) "topic")
              (data (i32.const 16) "payload")
              (data (i32.const 32) "hp")
              (func (export "tick") (param f32)
                (call $emit (i32.const 0) (i32.const 5) (i32.const 16) (i32.const 7))
                (call $set (i32.const 32) (i32.const 2) (f32.const 42))
              )
            )
            "#,
        )
        .unwrap()
    }

    #[test]
    fn sandboxed_wasm_runs_with_bounded_host_commands() {
        let mut extension =
            WasmExtension::new(&host_module(), WasmExtensionConfig::default()).unwrap();
        let frame = extension.tick(1.0 / 60.0).unwrap();
        assert_eq!(
            frame.commands,
            vec![
                crate::ExtensionCommand::Emit {
                    topic: "topic".into(),
                    payload: "payload".into()
                },
                crate::ExtensionCommand::SetFloat {
                    key: "hp".into(),
                    value: 42.0
                }
            ]
        );
    }

    #[test]
    fn wasm_sandbox_enforces_fuel_and_quota_limits() {
        let looping =
            wat::parse_str(r#"(module (func (export "tick") (param f32) (loop $l (br $l))))"#)
                .unwrap();
        let mut extension = WasmExtension::new(
            &looping,
            WasmExtensionConfig {
                max_fuel_per_tick: 10_000,
                ..WasmExtensionConfig::default()
            },
        )
        .unwrap();
        assert_eq!(
            extension.tick(0.016).unwrap_err(),
            ExtensionError::TimeBudget
        );
        let mut extension = WasmExtension::new(
            &host_module(),
            WasmExtensionConfig {
                max_commands: 1,
                ..WasmExtensionConfig::default()
            },
        )
        .unwrap();
        assert_eq!(
            extension.tick(0.016).unwrap_err(),
            ExtensionError::CommandQuota
        );
    }

    #[test]
    fn wasm_adapter_runs_under_extension_host_lifecycle() {
        use crate::{EXTENSION_API_VERSION, Extension, ExtensionHost, ExtensionManifest};
        use voxy_core::CancelToken;

        let adapter = WasmExtensionAdapter::new(
            &host_module(),
            WasmExtensionConfig {
                max_commands: 8,
                ..WasmExtensionConfig::default()
            },
        )
        .unwrap();
        let manifest = ExtensionManifest {
            name: "wasm-host".into(),
            api_version: EXTENSION_API_VERSION,
            max_step_micros: 10_000,
            max_memory_bytes: 1 << 20,
            max_commands: 8,
            max_events: 8,
        };
        let cancel = CancelToken::new();
        let mut host = ExtensionHost::new(adapter, manifest, &cancel).unwrap();
        host.tick(1.0 / 60.0, &cancel).unwrap();
        let commands = host.take_commands();
        assert_eq!(commands.len(), 2);
        assert!(matches!(commands[0], crate::ExtensionCommand::Emit { .. }));
        host.stop(&cancel).unwrap();
        let _: &dyn Extension =
            &WasmExtensionAdapter::new(&host_module(), WasmExtensionConfig::default()).unwrap();
    }

    #[test]
    fn wasm_sandbox_memory_limiter_rejects_growth() {
        let grow = wat::parse_str(
            r#"(module
                 (memory (export "memory") 1)
                 (func (export "tick") (param f32)
                   (drop (memory.grow (i32.const 1)))))"#,
        )
        .unwrap();
        let mut extension = WasmExtension::new(
            &grow,
            WasmExtensionConfig {
                max_memory_bytes: 65_536,
                ..WasmExtensionConfig::default()
            },
        )
        .unwrap();
        let frame = extension.tick(0.016).unwrap();
        assert!(frame.commands.is_empty());
        assert_eq!(extension.memory_pages(), Some(1));
    }

    #[test]
    fn imports_and_oversized_memory_are_rejected() {
        let import = section(2, &[1, 1, b'e', 1, b'f', 0, 0]);
        let with_import = module_with_sections(&[import]);
        assert!(validate_wasm_module(&with_import).is_err());
        let huge = module_with_sections(&[memory(513)]);
        assert_eq!(
            validate_wasm_module(&huge).unwrap_err(),
            ExtensionError::MemoryQuota
        );
        assert!(validate_wasm_module(b"not wasm").is_err());
    }
}
