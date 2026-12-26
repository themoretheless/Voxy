//! OS-process extension sandbox with preemptive deadline cancellation.
use std::io::BufRead;
use std::time::Duration;
use voxy_gameplay::{ProcessSandbox, ProcessSandboxConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("VOXY_PROCESS_SANDBOX_EXAMPLE_CHILD").is_some() {
        for line in std::io::stdin().lock().lines() {
            match line?.trim() {
                "tick" => println!("VOXY:tick-ok"),
                "sleep" => std::thread::sleep(Duration::from_secs(5)),
                "stop" => break,
                _ => println!("VOXY:unknown"),
            }
        }
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let mut sandbox = ProcessSandbox::spawn(&ProcessSandboxConfig {
        program: exe.to_string_lossy().into_owned(),
        args: Vec::new(),
        env: vec![("VOXY_PROCESS_SANDBOX_EXAMPLE_CHILD".into(), "1".into())],
        timeout: Duration::from_secs(2),
    })?;
    println!("tick reply: {}", sandbox.request("tick")?);
    let outcome = sandbox.request_with_timeout("sleep", Duration::from_millis(100));
    println!("deadline reply: {outcome:?}");
    assert_eq!(outcome, Err(voxy_gameplay::ExtensionError::TimeBudget));
    Ok(())
}
