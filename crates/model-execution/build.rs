fn main() {
    // Cargo must recompile the frozen product library when the pinned Python source changes.
    if std::env::var_os("CARGO_FEATURE_EMBEDDED_PYTHON").is_some() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/cbpf/src");
        assert!(root.join("cbpf/__init__.py").is_file(), "Initialize the pinned CBPF submodule before building");
        println!("cargo:rerun-if-changed={}", root.display());
    }
    if std::env::var_os("CARGO_FEATURE_EMBEDDED_WASM").is_some() {
        println!("cargo:rerun-if-env-changed=CBPF_EMBEDDED_WASM_GUEST");
        let guest = embedded_input(std::env::var_os("CBPF_EMBEDDED_WASM_GUEST"))
            .expect("Provide the exact prepared execution guest");
        println!("cargo:rerun-if-changed={}", guest.display());
        println!("cargo:rustc-env=CBPF_EMBEDDED_WASM_GUEST={}", guest.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
}

fn embedded_input(input: Option<std::ffi::OsString>) -> Result<std::path::PathBuf, String> {
    use std::io::Read;
    let path = std::path::PathBuf::from(input.ok_or("Missing execution guest input")?);
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    if !path.is_file() { return Err("Execution guest must be a regular file".into()); }
    let mut file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    if size <= 8 || size > 128 * 1024 * 1024 { return Err("Invalid execution guest size".into()); }
    let mut header = [0; 8];
    file.read_exact(&mut header).map_err(|error| error.to_string())?;
    if header != *b"\0asm\x01\0\0\0" { return Err("Invalid execution guest header".into()); }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_input_rejects_missing_invalid_and_oversized_files() {
        let root = std::env::temp_dir().join(format!("cbpf-embedded-input-{}-{}",
            std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let guest = root.join("guest.wasm");
        let input = || Some(guest.clone().into_os_string());
        assert!(embedded_input(None).is_err());
        assert!(embedded_input(input()).is_err());
        assert!(embedded_input(Some(root.clone().into_os_string())).is_err());
        std::fs::write(&guest, b"not wasm data").unwrap();
        assert!(embedded_input(input()).unwrap_err().contains("header"));
        std::fs::write(&guest, b"\0asm\x01\0\0\0").unwrap();
        assert!(embedded_input(input()).unwrap_err().contains("size"));
        std::fs::OpenOptions::new().write(true).open(&guest).unwrap()
            .set_len(128 * 1024 * 1024 + 1).unwrap();
        assert!(embedded_input(input()).unwrap_err().contains("size"));
        std::fs::write(&guest, b"\0asm\x01\0\0\0\0").unwrap();
        assert_eq!(embedded_input(input()).unwrap(),guest.canonicalize().unwrap());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
