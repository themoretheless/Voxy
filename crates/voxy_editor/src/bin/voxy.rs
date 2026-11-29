//! Unified Voxy Agent-First OpenCLI binary (`voxy`).

fn main() {
    let code = voxy_editor::opencli::run_opencli_process(std::env::args().skip(1));
    if code != 0 {
        std::process::exit(code);
    }
}
