//! Preflight a WebAssembly extension module before host admission.
use voxy_gameplay::validate_wasm_module;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let minimal = b"\0asm\x01\0\0\0";
    let summary = validate_wasm_module(minimal)?;
    println!("minimal module: {summary:?}");

    let mut with_memory = minimal.to_vec();
    with_memory.extend_from_slice(&[5, 3, 1, 0, 1]);
    let summary = validate_wasm_module(&with_memory)?;
    println!("one-page memory: {summary:?}");

    let mut oversized = minimal.to_vec();
    oversized.extend_from_slice(&[5, 4, 1, 0, 0x81, 0x04]);
    assert!(validate_wasm_module(&oversized).is_err());
    println!("513-page memory rejected");
    Ok(())
}
