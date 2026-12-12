use super::*;
use std::fs;

#[test]
fn yaml_schema_and_order() {
    let value = Settings::parse("schema: 1\nentry: model.py\nimport_paths:\n  - ../../../components/**/cbpf\n  - helpers\n").unwrap();
    assert_eq!(value.import_paths, ["../../../components/**/cbpf", "helpers"]);
    assert!(Settings::parse("schema: 1\nentry: model.py").unwrap().import_paths.is_empty());
    for text in [
        "schema: 2\nentry: model.py", "schema: 1\nentry: ../model.py",
        "schema: 1\nentry: /model.py", "schema: 1\nentry: model.yml",
        "schema: 1\nentry: model.py\nentry: other.py",
        "schema: 1\nentry: model.py\nunknown: true",
        "schema: 1\nentry: model.py\nimport_paths: /tmp",
        "schema: 1\nentry: model.py\nimport_paths: [/tmp]",
    ] { assert!(Settings::parse(text).is_err(), "{text}"); }
}

#[test]
fn project_save_settings_and_detects_external_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let path = root.join(FILE_NAME);
    fs::write(root.join("model.py"), "").unwrap();
    let original = "# keep until changed\nschema: 1\nentry: model.py\n";
    fs::write(&path, original).unwrap();
    let mut project = Project::load(&path).unwrap();
    let mut settings = project.settings.clone();
    project.save_settings(&settings).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    settings.import_paths = vec!["../helpers".into(), "lib/**".into()];
    project.save_settings(&settings).unwrap();
    assert_eq!(Project::load(&path).unwrap().settings, settings);
    assert_eq!(fs::read_to_string(&path).unwrap(), settings.to_yaml().unwrap());
    let mut invalid = settings.clone();
    invalid.entry = "missing.py".into();
    assert!(project.save_settings(&invalid).is_err());
    assert_eq!(Project::load(&path).unwrap().settings, settings);
    fs::write(&path, "# externally changed\n").unwrap();
    assert!(project.save_settings(&settings).is_err());
    settings.import_paths.clear();
    assert!(project.save_settings(&settings).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "# externally changed\n");
}

#[test]
fn create_and_relative_folder_are_portable_and_no_clobber() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let model = root.join("assembly/cbpf");
    let helpers = root.join("components/a/cbpf");
    fs::create_dir_all(&model).unwrap();
    fs::create_dir_all(&helpers).unwrap();
    let entry = model.join("model.py");
    fs::write(&entry, "").unwrap();
    let project = Project::create(&entry).unwrap();
    assert_eq!(project.path, model.join(FILE_NAME));
    assert_eq!(project.entry().unwrap(), entry);
    assert!(Project::create(&entry).is_err());
    assert_eq!(project.relative_folder(&helpers).unwrap(), "../../components/a/cbpf");
    assert_eq!(project.relative_folder(&model).unwrap(), ".");
    let mut settings = project.settings.clone();
    settings.import_paths = vec!["../../components/**/cbpf".into(), ".".into()];
    assert_eq!(Settings::parse(&settings.to_yaml().unwrap()).unwrap(), settings);
    assert_eq!(fs::read_to_string(&project.path).unwrap(), project.source);
}

#[test]
fn nearest_descriptor_is_scoped_and_independent() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    for name in ["a", "b"] {
        fs::create_dir_all(root.join(name).join("nested")).unwrap();
        fs::write(root.join(name).join(FILE_NAME), "").unwrap();
    }
    let a = root.join("a/nested/model.py");
    let b = root.join("b/model.py");
    assert_eq!(associated(&a, Some(&root)).unwrap(), Some(root.join("a").join(FILE_NAME)));
    assert_eq!(associated(&b, Some(&root)).unwrap(), Some(root.join("b").join(FILE_NAME)));
    assert_eq!(associated(&a, None).unwrap(), None);
}

#[test]
fn descriptor_input_is_bounded_and_utf8() {
    assert!(Settings::parse(&" ".repeat(MAX_DESCRIPTOR + 1)).is_err());
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(FILE_NAME);
    fs::write(&path, [0xff, 0xfe]).unwrap();
    assert!(Project::load(&path).unwrap_err().contains("UTF-8"));
    fs::write(&path, " ".repeat(MAX_DESCRIPTOR + 1)).unwrap();
    assert!(Project::load(&path).unwrap_err().contains("64 KiB"));
}

#[test]
fn named_targets_order_roundtrip_and_reject_invalid_entries(){
    let source="schema: 2\nimport_paths: ['.']\ntargets:\n  - {name: Center, entry: center/model.py}\n  - {name: Edge, entry: edge/model.py}\n";
    let settings=Settings::parse(source).unwrap();
    assert_eq!(settings.targets.iter().map(|t|t.name.as_str()).collect::<Vec<_>>(),["Center","Edge"]);
    assert_eq!(Settings::parse(&settings.to_yaml().unwrap()).unwrap(),settings);
    for invalid in [source.replace("name: Edge","name: center"),source.replace("edge/model.py","center/model.py"),
        source.replace("edge/model.py","../outside.py"),source.replace("name: Edge","name: ''"),
        "schema: 2\ntargets: []".into(),format!("{source}entry: model.py\n")]{
        assert!(Settings::parse(&invalid).is_err(),"{invalid}");
    }
    let dir=tempfile::tempdir().unwrap();
    let root=dir.path().canonicalize().unwrap();
    let descriptor=root.join(FILE_NAME);
    fs::write(&descriptor,source).unwrap();
    for folder in ["center","edge"]{
        fs::create_dir(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("model.py"),"").unwrap();
    }
    let mut project=Project::load(&descriptor).unwrap();
    assert_eq!(project.entry().unwrap(),root.join("center/model.py"));
    assert_eq!(project.target_entry(1).unwrap(),root.join("edge/model.py"));
    let mut edited=settings.clone();
    edited.targets.swap(0,1);
    project.save_settings(&edited).unwrap();
    assert_eq!(Project::load(&descriptor).unwrap().entry().unwrap(),root.join("edge/model.py"));
    fs::remove_file(root.join("center/model.py")).unwrap();
    assert!(Project::load(&descriptor).is_err());
}
