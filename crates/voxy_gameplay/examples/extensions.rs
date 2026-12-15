//! Versioned extension lifecycle with quotas and cooperative cancellation.
use std::time::Duration;
use voxy_core::CancelToken;
use voxy_gameplay::{
    EXTENSION_API_VERSION, Extension, ExtensionCommand, ExtensionContext, ExtensionError,
    ExtensionHost, ExtensionManifest,
};

struct Health {
    ticks: u32,
}
impl Extension for Health {
    fn start(&mut self, _context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
        Ok(())
    }
    fn tick(&mut self, context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
        self.ticks += 1;
        context.charge_memory(64)?;
        context.command(ExtensionCommand::SetFloat {
            key: "health".into(),
            value: 100.0 - self.ticks as f32,
        })?;
        context.event(format!("health tick {}", self.ticks))
    }
    fn stop(&mut self, _context: &mut ExtensionContext<'_>) -> Result<(), ExtensionError> {
        Ok(())
    }
}

fn main() {
    let cancel = CancelToken::new();
    let manifest = ExtensionManifest {
        name: "health".into(),
        api_version: EXTENSION_API_VERSION,
        max_step_micros: 1_000,
        max_memory_bytes: 4_096,
        max_commands: 4,
        max_events: 4,
    };
    let mut host = ExtensionHost::new(Health { ticks: 0 }, manifest, &cancel).expect("host");
    for _ in 0..3 {
        host.tick(1.0 / 60.0, &cancel).expect("tick");
        std::thread::sleep(Duration::from_millis(1));
    }
    for command in host.take_commands() {
        println!("command: {command:?}");
    }
    for event in host.take_events() {
        println!("event: {event}");
    }
    host.stop(&cancel).expect("stop");
    println!("status: {:?}", host.status());
}
