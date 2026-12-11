//! Host-owned document and application scope, not CAD operation validation.

use serde_json::Value;

/// Trusted CBPF source owns modeling semantics. Only model-local command
/// families are forwarded; the host retains document and external I/O actions.
/// SolidCraft validates the actual command, parameters and selected entities.
pub(super) fn validate_callback(name: &str, params: &Value) -> Result<(), String> {
    let object = params.as_object().ok_or("CAD callback parameters must be an object")?;
    if ["document", "document_id", "allow_paths", "design_folders", "allow_open_design", "owner"]
        .iter().any(|key| object.contains_key(*key)) {
        return Err("The model cannot supply CAD authority fields".into());
    }
    let valid_name = !name.is_empty() && name.split('.').all(|part|
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
    let family = name.split('.').next().unwrap_or("");
    let model_local = matches!(family, "solid" | "surface" | "sketch" | "construct" |
        "parameters" | "body" | "component" | "occurrence" | "joint" | "sheet" |
        "plastic" | "model" | "timeline" | "named_selection" | "assembly" | "inspect" |
        "explode" | "appearance" | "material" | "expr" | "config")
        || matches!(name, "view.pick" | "document.inspect" | "document.revision");
    // Configurations, sheet.manage_rules and material.create own design state
    // in the pinned SolidCraft release (#102, I030s).
    // These otherwise model-related actions own external resources, global
    // state, or another document. They are not geometry-specific restrictions.
    // SolidCraft v0.57.0 engine/src/plugin.rs FILE_COMMANDS also classifies
    // these non-obvious operations as external effects. This is not a
    // geometry allowlist or a claim of full backend isolation.
    let external = name.starts_with("sketch.insert_") || name.split('.').skip(1).any(|part|
        part.starts_with("export") || part.starts_with("import") || part == "save")
        || matches!(name, "component.insert_design" | "component.paste_from_design" |
            "component.replace_with_link" | "component.relink" | "component.update_links" |
            "component.edit_in_place" | "component.extract" | "component.save_part" |
            "component.link_mode" | "component.set_link_parameters" | "component.unlock" |
            "component.links" | "assembly.propagate" | "inspect.where_used" |
            "sketch.insert_dxf" | "sketch.insert_svg" |
            "sheet.rule_library" | "plastic.manage_rules" |
            "material.delete" | "material.edit" | "appearance.favorite");
    if !valid_name || !model_local || external {
        return Err(format!("CAD command outside model document scope: {name}"));
    }
    Ok(())
}
