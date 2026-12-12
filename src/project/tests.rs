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
    assert_eq!(project.target_index(&entry), Some(0));
    assert_eq!(project.target_index(&model.join("helper.py")), None);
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
    assert_eq!(project.target_index(&root.join("center/model.py")), Some(0));
    assert_eq!(project.target_index(&root.join("edge/model.py")), Some(1));
    assert_eq!(project.target_index(&root.join("helper.py")), None);
    assert_eq!(project.target_index(&root.join("other/model.py")), None);
    let mut edited=settings.clone();
    edited.targets.swap(0,1);
    project.save_settings(&edited).unwrap();
    assert_eq!(Project::load(&descriptor).unwrap().entry().unwrap(),root.join("edge/model.py"));
    fs::remove_file(root.join("center/model.py")).unwrap();
    assert!(Project::load(&descriptor).is_err());
}

#[test]
fn actual_catalog_descriptors_match_published_targets_and_workspace_paths() {
    // These are exact catalog configuration files, not executable model fixtures.
    // Placeholder entries are only used by Project::load to check path handling.
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/catalog_projects.json")).unwrap();
    assert_eq!(fixture["catalog_revision"], "29b0c24dc9df69b8c6af7ec986594387285cd944");
    let rows = fixture["projects"].as_array().unwrap();
    assert_eq!(rows.len(), 33);
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let mut descriptors = std::collections::BTreeSet::new();
    for row in rows {
        let path = row["path"].as_str().unwrap();
        assert!(descriptors.insert(path), "Duplicate descriptor: {path}");
        let descriptor = root.join(path);
        assert!(descriptor.starts_with(&root));
        let folder = descriptor.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        fs::write(&descriptor, row["descriptor"].as_str().unwrap()).unwrap();
        for entry in row["entries"].as_array().unwrap() {
            let path = folder.join(entry.as_str().unwrap());
            assert!(path.starts_with(&root));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "# Descriptor-only test; do not execute.\n").unwrap();
        }
        for import in row["imports"].as_array().unwrap() {
            let path = root.join(import.as_str().unwrap());
            assert!(path.starts_with(&root));
            fs::create_dir_all(path).unwrap();
        }
    }

    let mut targets = 0;
    let mut cross_project_imports = 0;
    for row in rows {
        let path = row["path"].as_str().unwrap();
        let descriptor = root.join(path);
        let source = row["descriptor"].as_str().unwrap();
        let settings = Settings::parse(source).unwrap_or_else(|e| panic!("{path}: {e}"));
        let project = Project::load(&descriptor).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(project.settings, settings, "{path}");
        assert_eq!(project.source, source, "{path}");
        assert_eq!(Settings::parse(&settings.to_yaml().unwrap()).unwrap(), settings, "{path}");
        let ci: serde_yaml_ng::Value = serde_yaml_ng::from_str(row["ci"].as_str().unwrap()).unwrap();
        // Qualification-only variants are not published model targets.
        let published: Vec<&str> = match ci["variants"].as_sequence() {
            Some(variants) => variants.iter().map(|variant| variant["source"].as_str().unwrap()).collect(),
            None => vec![ci["source"].as_str().unwrap()],
        };
        let expected: Vec<&str> = published.iter().map(|source| source.strip_prefix("cbpf/").unwrap()).collect();
        let recorded: Vec<&str> = row["entries"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(recorded, expected, "{path}: catalog CI target order");
        assert_eq!(settings.schema, if expected.len() == 1 { 1 } else { 2 }, "{path}");
        let entries = if settings.schema == 1 { vec![settings.entry.as_str()] }
            else { settings.targets.iter().map(|target| target.entry.as_str()).collect() };
        assert_eq!(entries, expected, "{path}: Remote descriptor target order");
        let folder = project.path.parent().unwrap();
        for (index, entry) in expected.iter().enumerate() {
            let resolved = project.target_entry(index).unwrap();
            assert_eq!(resolved, folder.join(entry).canonicalize().unwrap(), "{path}");
            assert_eq!(project.target_index(&resolved), Some(index), "{path}: exact target identity");
            assert!(resolved.starts_with(folder), "{path}");
        }
        assert!(project.target_entry(expected.len()).is_err(), "{path}");
        targets += expected.len();
        let imports = row["imports"].as_array().unwrap();
        assert_eq!(settings.import_paths.len(), imports.len(), "{path}");
        let mut external_to_project = false;
        for (pattern, observed) in settings.import_paths.iter().zip(imports) {
            let resolved = folder.join(pattern).canonicalize().unwrap();
            let expected = root.join(observed.as_str().unwrap()).canonicalize().unwrap();
            assert!(resolved.is_dir() && resolved.starts_with(&root), "{path}");
            assert_eq!(resolved, expected, "{path}: ordered import path");
            external_to_project |= !resolved.starts_with(folder);
        }
        cross_project_imports += usize::from(external_to_project);
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), source, "{path}: read must not modify descriptor");
    }
    assert_eq!(targets, 51);
    assert_eq!(cross_project_imports, 8);
    println!("Catalog project configuration: 33 descriptors, 51 published targets, 8 projects with cross-component imports");
}
