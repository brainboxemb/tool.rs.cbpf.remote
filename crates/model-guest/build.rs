fn main() {
    let source=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/cbpf/src");
    assert!(source.join("cbpf/__init__.py").is_file(),"Initialize the pinned CBPF submodule");
    println!("cargo:rerun-if-changed={}",source.display());
}
