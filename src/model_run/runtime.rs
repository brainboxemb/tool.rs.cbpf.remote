//! Locate the model worker and source resources beside the application executable.

use std::path::{Path, PathBuf};

pub(super) struct ModelRuntime {
    pub(super) worker: PathBuf,
    pub(super) stdlib: PathBuf,
    pub(super) cbpf: PathBuf,
}

impl ModelRuntime {
    pub(super) fn discover() -> Result<Self, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Cannot locate CBPF Remote: {error}"))?;
        let root = executable.parent().ok_or("CBPF Remote has no executable directory")?;
        Self::at(root)
    }

    fn at(root: &Path) -> Result<Self, String> {
        let runtime = root.join("runtime");
        let worker = runtime.join(if cfg!(windows) { "cbpf-model-worker.exe" } else { "cbpf-model-worker" });
        let stdlib = runtime.join("Lib");
        let cbpf = runtime.join("cbpf");
        for required in [&worker, &stdlib.join("encodings").join("__init__.py"), &cbpf.join("src").join("cbpf").join("__init__.py")] {
            if !required.is_file() {
                return Err(format!("Incomplete CBPF Remote package: missing {}. Extract the complete archive.",
                    required.display()));
            }
        }
        Ok(Self { worker, stdlib, cbpf })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Directory(PathBuf);
    impl Drop for Directory {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn resolves_only_executable_relative_resources_and_reports_missing_files() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = Directory(std::env::temp_dir().join(format!("CBPF relocated test {} {stamp}", std::process::id())));
        let runtime = root.0.join("runtime");
        let worker = runtime.join(if cfg!(windows) { "cbpf-model-worker.exe" } else { "cbpf-model-worker" });
        let encodings = runtime.join("Lib").join("encodings").join("__init__.py");
        let library = runtime.join("cbpf").join("src").join("cbpf").join("__init__.py");
        for (index, required) in [&worker, &encodings, &library].iter().enumerate() {
            let error = ModelRuntime::at(&root.0).err().unwrap();
            assert!(error.contains("Incomplete CBPF Remote package"));
            let display = required.display().to_string();
            assert!(error.contains(display.as_str()), "step {index}: {error}");
            fs::create_dir_all(required.parent().unwrap()).unwrap();
            fs::write(required, b"fixture").unwrap();
        }
        let resolved = ModelRuntime::at(&root.0).unwrap();
        assert_eq!(resolved.worker, worker);
        assert_eq!(resolved.stdlib, runtime.join("Lib"));
        assert_eq!(resolved.cbpf, runtime.join("cbpf"));
        fs::remove_file(library).unwrap();
        assert!(ModelRuntime::at(&root.0).is_err());
    }
}
