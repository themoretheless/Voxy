fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // Fail at link time if a dependency would otherwise break NativeActivity
        // on startup. Oboe links the static NDK libc++ without its ABI runtime.
        println!("cargo::rustc-link-arg-cdylib=-Wl,--no-undefined");
        if std::env::var_os("CARGO_FEATURE_GAME").is_some() {
            println!("cargo::rustc-link-arg-cdylib=-lc++abi");
        }
    }
}
