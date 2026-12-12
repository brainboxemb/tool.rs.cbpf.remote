//! Resolve SolidCraft's documented local control endpoint.
//! Authentication and native commands remain exclusively in the connection worker.

use super::Config;
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

const ENABLE_CONTROL: &str = "Start SolidCraft and enable Preferences > Assistant > Agents through MCP.";

fn discovery_hint() -> &'static str {
    #[cfg(windows)]
    { "For MSIX installations, the control folder may be under Packages/<package>/LocalCache/Local/SolidCraft/control. Use SOLIDCRAFT_CONTROL_DIR or manual connection if the folder differs." }
    #[cfg(not(windows))]
    { "Use SOLIDCRAFT_CONTROL_DIR or manual connection if the control folder differs." }
}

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
    let discovery = dir.join("current.port");
    let mut text = String::new();
    let file = File::open(&discovery).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("No SolidCraft control session found: missing discovery file {}. {} {}",
                discovery.display(), ENABLE_CONTROL, discovery_hint())
        } else {
            format!("Cannot open SolidCraft discovery file {} ({:?}).",
                discovery.display(), error.kind())
        }
    })?;
    if !file.metadata().map_err(|error| format!("Cannot inspect SolidCraft discovery file {} ({:?}).",
        discovery.display(), error.kind()))?.is_file() {
        return Err(format!("SolidCraft discovery path is not a regular file: {}.", discovery.display()));
    }
    file.take(65).read_to_string(&mut text).map_err(|error|
        format!("Cannot read SolidCraft discovery file {} ({:?}).", discovery.display(), error.kind()))?;
    if text.len() > 64 {
        return Err(format!("SolidCraft discovery file exceeds 64 bytes: {}.", discovery.display()));
    }
    let port = text.trim().parse::<u16>().ok().filter(|port| *port != 0)
        .ok_or_else(|| format!("Invalid port in SolidCraft discovery file {}.", discovery.display()))?;
    let token_file = dir.join(format!("{port}.token"));
    let metadata = std::fs::metadata(&token_file).map_err(|error|
        format!("SolidCraft port {port} was discovered, but token file {} is unavailable ({:?}). Restart SolidCraft or check the control folder.",
            token_file.display(), error.kind()))?;
    if !metadata.is_file() {
        return Err(format!("SolidCraft token path is not a regular file: {}.", token_file.display()));
    }
    // Only the worker reads the token and checks the authenticated loopback endpoint.
    Ok(Config { port, token_file })
}

pub fn discover() -> Result<Config, String> {
    let dir = control_dir(|name| std::env::var_os(name)).ok_or_else(||
        format!("Cannot locate the SolidCraft control directory from the user data environment. {}", discovery_hint()))?;
    discover_at(&dir)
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
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let discovery = dir.join("current.port");
        let failure = || discover_at(dir).err().expect("expected discovery failure");
        let missing = failure();
        assert!(missing.contains("missing discovery file") && missing.contains("current.port"));
        assert!(missing.contains("SOLIDCRAFT_CONTROL_DIR"));
        std::fs::create_dir(&discovery).unwrap();
        let directory = failure();
        // Windows may refuse to open a directory before metadata is available.
        assert!(directory.contains("not a regular file") || directory.contains("Cannot open"));
        std::fs::remove_dir(&discovery).unwrap();
        for text in ["0", "65536", "bad-port-value"] {
            std::fs::write(&discovery, text).unwrap();
            let error = failure();
            assert!(error.contains("Invalid port"));
            if text == "bad-port-value" { assert!(!error.contains(text)); }
        }
        std::fs::write(&discovery, "1".repeat(65)).unwrap();
        assert!(failure().contains("exceeds 64 bytes"));
        std::fs::write(&discovery, [0xff]).unwrap();
        assert!(failure().contains("Cannot read"));
        std::fs::write(&discovery, "27879\n").unwrap();
        let missing_token = failure();
        assert!(missing_token.contains("27879.token") && missing_token.contains("unavailable"));
        let token = dir.join("27879.token");
        std::fs::create_dir(&token).unwrap();
        assert!(failure().contains("token path is not a regular file"));
        std::fs::remove_dir(&token).unwrap();
        std::fs::write(&token, "fixture-secret").unwrap();
        let config = discover_at(dir).unwrap();
        assert_eq!(config.port, 27879);
        assert_eq!(config.token_file, token);
    }
}
