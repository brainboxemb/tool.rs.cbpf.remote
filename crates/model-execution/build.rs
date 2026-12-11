fn main() {
    // Cargo must recompile the frozen product library when the pinned Python source changes.
    if std::env::var_os("CARGO_FEATURE_EMBEDDED_PYTHON").is_some() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/cbpf/src");
        assert!(root.join("cbpf/__init__.py").is_file(), "Initialize the pinned CBPF submodule before building");
        println!("cargo:rerun-if-changed={}", root.display());
    }
    if std::env::var_os("CARGO_FEATURE_EMBEDDED_WASM").is_some() {
        println!("cargo:rerun-if-env-changed=CBPF_EMBEDDED_WASM_GUEST");
        let guest = std::path::PathBuf::from(std::env::var_os("CBPF_EMBEDDED_WASM_GUEST")
            .expect("Prepare the exact execution guest using cbpf_remote_ci before building"));
        let guest = guest.canonicalize().expect("Embedded execution guest missing");
        assert!(guest.is_file(), "Embedded execution guest must be a file");
        let size = std::fs::metadata(&guest).unwrap().len();
        assert!(size > 8 && size <= 128 * 1024 * 1024, "Invalid embedded execution guest size");
        println!("cargo:rerun-if-changed={}", guest.display());
        println!("cargo:rustc-env=CBPF_EMBEDDED_WASM_GUEST={}", guest.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
}
