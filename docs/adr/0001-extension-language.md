# ADR 0001: extension language and host contract

## Status
Accepted.

## Context
`ENG-13` requires a versioned public contract, lifecycle, commands, events,
diagnostics, time/memory quotas and forced cancellation. Voxy is a Rust
workspace with strict crate boundaries and no runtime dynamic linker in the
default player. Extensions may be trusted project code or third-party code that
must not corrupt the frame.

## Decision
1. The **in-process contract is a Rust trait** (`voxy_gameplay::Extension`) and
   the host owns lifecycle, cancellation, quotas and diagnostics. This keeps the
   first adapter deterministic, testable and free of FFI.
2. The **public wire contract is host-neutral**: manifest `api_version` is
   checked (`EXTENSION_API_VERSION`), and the only extension outputs are
   `ExtensionCommand`/`ExtensionEvent` values plus diagnostics. A later WASM
   adapter must implement the same trait facade; it does not get direct
   `SceneGraph` or device access.
3. Untrusted extensions should run in a WASM sandbox with fuel/time limits and
   a bounded memory. The current Rust adapter is for project-owned extensions
   and is not a security boundary by itself.
4. Cancellation is cooperative inside the extension plus a host wall-clock
   check; a non-returning native extension cannot be preempted safely. The host
   marks it failed and stops draining commands.
5. Commands and events are admitted only through `ExtensionContext`, so quotas
   and string limits apply before the host publishes anything.

## Consequences
- Adding a WASM runtime is an adapter task, not an API break.
- Extensions cannot silently mutate scenes or audio; they emit typed commands.
- Native extensions require trust until a sandboxed adapter exists.
- Time quotas are post-hoc for native code; WASM fuel is the long-term
  preemptive mechanism.
