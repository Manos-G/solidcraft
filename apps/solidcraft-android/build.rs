fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // Android Bionic caps process-wide `pthread_key_t` slots at 128 (shared with ART,
        // Bionic itself, Vulkan/GLES drivers, etc.), while Rust's Android targets lack native
        // ELF TLS and allocate one `pthread_key_t` per `thread_local!`. SolidCraft + SolidCore
        // + dependencies have >390 `thread_local!` statics, exhausting Bionic's 128-key cap and
        // aborting inside `LazyKey::lazy_init`. Multiplex all `pthread_key_*` calls inside this
        // cdylib onto a single real Bionic `pthread_key_t` (see `src/tls_keys.rs`).
        for sym in ["pthread_key_create", "pthread_key_delete", "pthread_getspecific", "pthread_setspecific"] {
            println!("cargo:rustc-cdylib-link-arg=-Wl,--wrap={sym}");
        }
    }
}
