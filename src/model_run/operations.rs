//! Bound model operations forwarded unchanged to the run's explicit document.
//! CBPF translates geometry; SolidCraft validates dimensions and placement.

use serde_json::Value;

pub(super) fn validate_declaration(params: &Value, geometry_started: bool) -> Result<(), String> {
    if geometry_started {
        return Err("Parameter declaration after geometry creation".into());
    }
    let object = params.as_object().ok_or("Parameter declaration must be an object")?;
    if object.len() != 3 || !["name", "expression", "unit"].iter().all(|key| object.contains_key(*key)) {
        return Err("Parameter declaration requires name, expression and unit".into());
    }
    let name = params["name"].as_str().ok_or("Parameter name must be a string")?;
    let mut chars = name.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Invalid parameter name".into());
    }
    if !params["expression"].is_number() &&
        !params["expression"].as_str().is_some_and(|s| !s.trim().is_empty()) {
        return Err("Parameter expression must be a number or non-empty string".into());
    }
    if !matches!(params["unit"].as_str(), Some("mm" | "")) {
        return Err("Unsupported parameter unit".into());
    }
    Ok(())
}

pub(super) fn validate_native(name: &str, params: &Value, observed: &[String]) -> Result<(), String> {
    let allowed: &[&str] = match name {
        "solid.box" => &["length", "width", "height", "corner", "center", "operation", "body_name", "targets"],
        "solid.sphere" => &["radius", "center", "operation", "body_name"],
        "solid.cylinder" => &["diameter", "height", "base", "axis", "operation", "body_name"],
        _ => return Err(format!("unsupported native command: {name}")),
    };
    let object = params.as_object().ok_or("native parameters must be an object")?;
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("unsupported {name} parameter"));
    }
    match params["operation"].as_str() {
        Some("new") if !object.contains_key("targets") => {}
        Some("cut" | "join" | "intersect") if name == "solid.box" && !object.contains_key("body_name") => {
            let targets = params["targets"].as_array().filter(|items| items.len() == 1)
                .ok_or("solid.box Boolean requires one observed target")?;
            let target = targets[0].as_str().filter(|value| !value.is_empty())
                .ok_or("solid.box Boolean target must be a body name")?;
            if !observed.iter().any(|value| value == target) {
                return Err("solid.box Boolean target was not observed in this run".into());
            }
        }
        _ => return Err(format!("unsupported {name} operation or parameter")),
    }
    if name == "solid.box" && object.contains_key("corner") && object.contains_key("center") {
        return Err("solid.box cannot specify both corner and center".into());
    }
    Ok(())
}

/// Use the actual body inventory returned by SolidCraft, not requested names.
/// CBPF independently validates the body transition.
pub(super) fn observed_bodies(response: &Value) -> Result<Vec<String>, String> {
    let rows = response["bodies"].as_array().ok_or("Missing SolidCraft body inventory")?;
    let mut names = Vec::with_capacity(rows.len());
    for row in rows {
        let name = row.as_str().filter(|name| !name.is_empty()).ok_or("Invalid SolidCraft body name")?;
        if names.iter().any(|existing| existing == name) {
            return Err("Duplicate SolidCraft body name".into());
        }
        names.push(name.to_owned());
    }
    Ok(names)
}
