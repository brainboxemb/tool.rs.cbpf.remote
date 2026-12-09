fn main() {
    // Cargo must recompile the frozen product library when the pinned Python source changes.
    if std::env::var_os("CARGO_FEATURE_EMBEDDED_PYTHON").is_some() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/cbpf/src");
        assert!(root.join("cbpf/__init__.py").is_file(), "Initialize the pinned CBPF submodule before building");
        println!("cargo:rerun-if-changed={}", root.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
}
