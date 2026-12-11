use std::{fs,io::Write,path::{Path,PathBuf},process::{Command,Stdio}};

fn main() {
    let source=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/cbpf/src");
    assert!(source.join("cbpf/__init__.py").is_file(),"Initialize the pinned CBPF submodule");
    println!("cargo:rerun-if-changed={}",source.display());
    println!("cargo:rerun-if-changed=portable.json");
    // Pure-Python compatibility edits from the previously qualified runtime,
    // applied only to exact upstream stdlib blobs. No host capabilities added.
    let rows:serde_json::Value=serde_json::from_str(include_str!("portable.json")).unwrap();
    let out=PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let portable=out.join("portable");
    fs::create_dir_all(&portable).unwrap();
    let root=Path::new(rustpython_pylib::LIB_PATH);
    for row in rows.as_array().unwrap(){
        let name=row["path"].as_str().unwrap();
        assert!(matches!(name,"contextlib.py"|"inspect.py"|"tokenize.py"|"fnmatch.py"));
        let path=root.join(name);
        // Cargo Git checkouts on Windows may use CRLF. Verify canonical LF
        // bytes against the exact upstream blob, without Git content filters.
        let mut text=fs::read_to_string(&path).unwrap().replace("\r\n","\n");
        let mut hash=Command::new("git").args(["hash-object","--no-filters","--stdin"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        hash.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        let hash=hash.wait_with_output().unwrap();
        assert!(hash.status.success());
        assert_eq!(String::from_utf8(hash.stdout).unwrap().trim(),row["blob"].as_str().unwrap(),"Unexpected stdlib blob: {name}");
        for edit in row["edits"].as_array().unwrap(){
            let old=edit["old"].as_str().unwrap();
            assert_eq!(text.matches(old).count(),1,"Ambiguous stdlib edit: {name}");
            text=text.replacen(old,edit["new"].as_str().unwrap(),1);
        }
        let target=portable.join(name);
        if fs::read_to_string(&target).ok().as_deref()!=Some(&text){fs::write(target,text).unwrap();}
    }
    let generated=format!("rustpython_vm::py_freeze!(dir={:?})",portable.to_str().unwrap());
    let target=out.join("portable.rs");
    if fs::read_to_string(&target).ok().as_deref()!=Some(&generated){fs::write(target,generated).unwrap();}
}
