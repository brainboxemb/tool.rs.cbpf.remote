//! Resolve packaged dependencies and SolidCraft's documented local discovery.
//! Authentication and native commands remain exclusively in the connection worker.

use crate::connection::Config;
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

const NO_DESKTOP: &str = "No SolidCraft control session found. Start SolidCraft and enable Preferences > Assistant > Agents through MCP.";

pub(super) fn control_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |name| env(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(path) = get("SOLIDCRAFT_CONTROL_DIR") { return Some(path); }
    #[cfg(windows)]
    { get("LOCALAPPDATA").map(|path| path.join("SolidCraft/control")) }
    #[cfg(not(windows))]
    { get("XDG_DATA_HOME").or_else(|| get("HOME").map(|path| path.join(".local/share")))
        .map(|path| path.join("solidcraft/control")) }
}

pub(super) fn discover_at(dir: &Path) -> Result<Config, String> {
    let mut text = String::new();
    File::open(dir.join("current.port")).and_then(|file| file.take(65).read_to_string(&mut text))
        .map_err(|_| NO_DESKTOP.to_owned())?;
    if text.len() > 64 { return Err(NO_DESKTOP.into()); }
    let port = text.trim().parse::<u16>().ok().filter(|port| *port != 0)
        .ok_or(NO_DESKTOP)?;
    let token_file = dir.join(format!("{port}.token"));
    if !token_file.is_file() { return Err(NO_DESKTOP.into()); }
    // Only the worker reads the token and checks the authenticated loopback endpoint.
    Ok(Config { port, token_file })
}

pub(super) fn discover() -> Result<Config, String> {
    let dir = control_dir(|name| std::env::var_os(name)).ok_or(NO_DESKTOP)?;
    discover_at(&dir)
}

pub(super) fn root() -> Result<PathBuf, String> {
    std::env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf))
        .ok_or_else(|| "Cannot locate CBPF Remote executable".into())
}

pub(super) fn runtime_at(root: &Path) -> Option<(PathBuf, PathBuf)> {
    let python = root.join(if cfg!(windows) { "runtime/python/python.exe" } else { "runtime/python/bin/python3" });
    let cbpf = root.join("runtime/cbpf");
    if python.is_file() && cbpf.join("src/cbpf/__init__.py").is_file() {
        Some((python, cbpf))
    } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn user_data_and_override_match_solidcraft_contract() {
        let custom = control_dir(|name| (name == "SOLIDCRAFT_CONTROL_DIR").then(|| "custom".into()));
        assert_eq!(custom, Some(PathBuf::from("custom")));
        let default = control_dir(|name| match name {
            "LOCALAPPDATA" | "XDG_DATA_HOME" => Some("user-data".into()),
            _ => None,
        });
        assert_eq!(default, Some(PathBuf::from("user-data").join(
            if cfg!(windows) { "SolidCraft/control" } else { "solidcraft/control" })));
        assert!(control_dir(|_| None).is_none());
    }
    #[test]
    fn discovery_requires_valid_named_endpoint() {
        let dir = std::env::temp_dir().join(format!("cbpf-discovery-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(discover_at(&dir).is_err());
        for text in ["0", "65536", "bad", &"1".repeat(65)] {
            std::fs::write(dir.join("current.port"), text).unwrap();
            assert!(discover_at(&dir).is_err());
        }
        std::fs::write(dir.join("current.port"), "27879\n").unwrap();
        assert!(discover_at(&dir).is_err());
        std::fs::write(dir.join("27879.token"), "fixture").unwrap();
        let config = discover_at(&dir).unwrap();
        assert_eq!(config.port, 27879);
        assert_eq!(config.token_file, dir.join("27879.token"));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn runtime_is_relative_to_executable_not_working_directory() {
        let dir = std::env::temp_dir().join(format!("cbpf bundle {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(runtime_at(&dir).is_none());
        let python = dir.join(if cfg!(windows) { "runtime/python/python.exe" } else { "runtime/python/bin/python3" });
        let cbpf = dir.join("runtime/cbpf");
        std::fs::create_dir_all(python.parent().unwrap()).unwrap();
        std::fs::create_dir_all(cbpf.join("src/cbpf")).unwrap();
        std::fs::write(&python, "").unwrap();
        std::fs::write(cbpf.join("src/cbpf/__init__.py"), "").unwrap();
        assert_eq!(runtime_at(&dir), Some((python, cbpf)));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
