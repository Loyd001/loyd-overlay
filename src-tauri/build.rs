fn main() {
    // `tauri_build` generates the Windows resource bundle and the capability
    // schema. It cannot run for the wasm32 build of the parser — that build
    // exists so the log service can re-derive an uploaded fight with the same
    // code the client ran, and it has no Tauri in it at all.
    #[cfg(feature = "desktop")]
    tauri_build::build();
    // loyd-overlay: comctl32 loaded on first use. The unit-test binary has no
    // Common Controls 6 manifest (the app has Tauri's); a dependency's
    // TaskDialogIndirect import then stopped every test run with
    // STATUS_ENTRYPOINT_NOT_FOUND. The app itself is unchanged.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/DELAYLOAD:comctl32.dll");
        println!("cargo:rustc-link-arg=delayimp.lib");
    }
}
