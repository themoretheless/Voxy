//! Embedded WebAssembly extension host with fuel and string quotas.
use voxy_gameplay::{WasmExtension, WasmExtensionConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wasm = wat::parse_str(
        r#"
        (module
          (import "voxy" "emit" (func $emit (param i32 i32 i32 i32)))
          (memory (export "memory") 1)
          (data (i32.const 0) "status")
          (data (i32.const 16) "running")
          (func (export "tick") (param f32)
            (call $emit (i32.const 0) (i32.const 6) (i32.const 16) (i32.const 7))
          )
        )
        "#,
    )?;
    let mut extension = WasmExtension::new(&wasm, WasmExtensionConfig::default())?;
    let frame = extension.tick(1.0 / 60.0)?;
    println!("commands: {:?}", frame.commands);
    println!("start: {:?}", extension.start()?);
    Ok(())
}
