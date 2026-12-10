use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("CBPF Explorer {} {stamp} {id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}
impl Drop for Folder {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn nested_files_and_project_descriptor_keep_directory_order() {
    let dir = Folder::new();
    let root = &dir.0;
    fs::create_dir(root.join("cbpf")).unwrap();
    fs::write(root.join("cbpf/model.py"), "Box(1,2,3)").unwrap();
    fs::write(root.join("cbpf/proj.yml"), "schema: 1").unwrap();
    fs::write(root.join("model.yml"), "title: Box").unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    let tree = Inventory::scan(root).unwrap();
    assert!(!tree.incomplete);
    assert_eq!(tree.entries.len(), 2);
    assert_eq!(tree.entries[0].path, root.join("cbpf"));
    let children = tree.entries[0].children.as_ref().unwrap();
    assert_eq!(children.len(), 2);
    assert_eq!(children[0].path, root.join("cbpf/model.py"));
    assert_eq!(tree.source_path(&root.join("cbpf/model.py")).unwrap(), root.join("cbpf/model.py"));
    assert_eq!(tree.project_path(&root.join("cbpf/proj.yml")).unwrap(), root.join("cbpf/proj.yml"));
    assert!(tree.source_path(&root.join("cbpf/proj.yml")).is_err());
    assert!(tree.project_path(&root.join("model.yml")).is_err());
    assert!(Inventory::scan(&root.join("model.yml")).is_err());
}

#[test]
fn refresh_and_recheck_reject_outside_or_deleted_source() {
    let dir = Folder::new();
    let root = &dir.0;
    fs::create_dir(root.join("model")).unwrap();
    let outside = root.join("outside.py");
    fs::write(&outside, "").unwrap();
    let tree = Inventory::scan(&root.join("model")).unwrap();
    assert!(tree.source_path(&outside).is_err());
    let new_file = root.join("model/new.py");
    fs::write(&new_file, "").unwrap();
    assert!(tree.entries.is_empty());
    let updated = Inventory::scan(&tree.root).unwrap();
    assert_eq!(updated.entries.len(), 1);
    fs::remove_file(&new_file).unwrap();
    assert!(updated.source_path(&new_file).is_err());
}

#[test]
fn scan_limits_are_explicit_and_bounded() {
    let dir = Folder::new();
    let root = &dir.0;
    for name in ["a.py","b.py","c.py"] { fs::write(root.join(name), "").unwrap(); }
    let limited = Inventory::scan_with_limits(root, 2, MAX_DEPTH).unwrap();
    assert_eq!(limited.entries.len(), 2);
    assert!(limited.incomplete);
    fs::create_dir(root.join("first")).unwrap();
    fs::create_dir(root.join("first/second")).unwrap();
    fs::write(root.join("first/second/model.py"), "").unwrap();
    let shallow = Inventory::scan_with_limits(root, MAX_ENTRIES, 2).unwrap();
    assert!(shallow.incomplete);
    let first = shallow.entries.iter().find(|e| e.path == root.join("first")).unwrap();
    let second = &first.children.as_ref().unwrap()[0];
    assert!(second.children.as_ref().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn symlink_cycles_and_outside_files_are_excluded() {
    let dir = Folder::new();
    let outside = Folder::new();
    fs::write(outside.0.join("model.py"), "").unwrap();
    std::os::unix::fs::symlink(&dir.0, dir.0.join("cycle")).unwrap();
    std::os::unix::fs::symlink(outside.0.join("model.py"), dir.0.join("linked.py")).unwrap();
    let tree = Inventory::scan(&dir.0).unwrap();
    assert!(tree.entries.is_empty());
    assert!(tree.incomplete);
    assert!(tree.source_path(&dir.0.join("linked.py")).is_err());
}
