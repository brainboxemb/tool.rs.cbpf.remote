//! Supported native operations in the trusted Remote pilot.
//! CBPF translates geometry; SolidCraft validates dimensions and placement.

use serde_json::Value;

pub(super) fn validate_native(name: &str, params: &Value) -> Result<(), String> {
    let allowed: &[&str] = match name {
        "solid.box" => &["length", "width", "height", "corner", "center", "operation", "body_name"],
        "solid.sphere" => &["radius", "center", "operation", "body_name"],
        "solid.cylinder" => &["diameter", "height", "base", "axis", "operation", "body_name"],
        _ => return Err(format!("unsupported native command: {name}")),
    };
    let object = params.as_object().ok_or("native parameters must be an object")?;
    if params["operation"] != "new" || object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("unsupported {name} operation or parameter"));
    }
    if name == "solid.box" && object.contains_key("corner") && object.contains_key("center") {
        return Err("solid.box cannot specify both corner and center".into());
    }
    Ok(())
}
