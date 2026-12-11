//! Read-only Assistant reference tools over the same verified catalog as the GUI.
// Adapted from Forge CAD Remote src/forge_reference.rs (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
use super::{Catalog, Entry};
use serde_json::{Value, json};

const RESPONSE_LIMIT: usize = 24 * 1024;

impl Catalog {
    fn authoring_index(&self, category: &str) -> Result<Value, String> {
        if category.is_empty() || category.len() > 64 {
            return Err("Invalid API category".into());
        }
        let mut result = self.authoring_identity();
        if category == "index" {
            result["categories"] = json!(self.categories().map(|(id, title)| {
                json!({"id": id, "title": title, "count": self.search("", Some(id)).len()})
            }).collect::<Vec<_>>());
            result["operation_count"] = json!(self.entries.iter().filter(|row| !row.geometry).count());
            result["geometry_types"] = json!(self.entries.iter().filter(|row| row.geometry)
                .map(|row| &row.name).collect::<Vec<_>>());
        } else {
            // The upstream catalog includes nested category IDs with a slash.
            // Accept only exact catalog keys, never interpret them as paths.
            if !self.categories.contains_key(category) {
                return Err("Unknown API category; call api_index with category=index".into());
            }
            result["operations"] = json!(self.search("", Some(category)).into_iter()
                .map(|row| json!({"id": row.id, "name": row.name,
                    "syntax": row.syntax, "summary": row.summary}))
                .collect::<Vec<_>>());
        }
        bounded(result)
    }

    fn authoring_lookup(&self, name: &str) -> Result<Value, String> {
        if name.is_empty() || name.len() > 128 ||
            !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
            return Err("Invalid API reference query".into());
        }
        let mut result = self.authoring_identity();
        let candidates = if let Some(row) = self.detail(name) {
            vec![row]
        } else {
            self.entries.iter().filter(|row| matches_name(row, name)).collect::<Vec<_>>()
        };
        match candidates.as_slice() {
            [] => return Err("Unknown public modeling operation; call api_index and use its exact ID".into()),
            [row] => {
                let mut detail = row.detail.clone();
                if let Some(examples) = detail.get_mut("examples").and_then(Value::as_array_mut) {
                    for example in examples {
                        if let Some(fields) = example.as_object_mut() {
                            fields.remove("expected");
                            fields.remove("expected_file");
                        }
                    }
                }
                detail.as_object_mut().ok_or("Invalid reference entry")?.remove("evidence");
                result[if row.geometry { "geometry_type" } else { "operation" }] = detail;
            }
            _ => {
                result["status"] = json!("ambiguous");
                result["candidates"] = json!(candidates.iter().map(|row|
                    json!({"id": row.id, "syntax": row.syntax})).collect::<Vec<_>>());
            }
        }
        bounded(result)
    }

    fn authoring_identity(&self) -> Value {
        json!({"status": "matched", "step": self.step, "revision": self.revision,
            "scope": "Upstream CBPF modeling reference; not proof of execution support or an execution grant."})
    }
}

fn bounded(value: Value) -> Result<Value, String> {
    if value.to_string().len() > RESPONSE_LIMIT {
        return Err("Reference response exceeds bound; use a narrower query".into());
    }
    Ok(value)
}

fn matches_name(row: &Entry, query: &str) -> bool {
    if row.name == query { return true; }
    row.detail["implementation"].as_array().is_some_and(|items| items.iter().any(|item| {
        let Some(symbol) = item["symbol"].as_str() else { return false; };
        let public = symbol.strip_suffix(".__init__").unwrap_or(symbol);
        if public == query { return true; }
        if matches!(row.detail["form"].as_str(), Some("constructor" | "function" | "decorator")) {
            return public.strip_prefix("cbpf.") == Some(query);
        }
        let mut parts = public.rsplitn(3, '.');
        let Some(member) = parts.next() else { return false; };
        let Some(owner) = parts.next() else { return false; };
        query == format!("{owner}.{member}")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reference::{MODELING, PROVENANCE};

    fn matched() -> Catalog {
        let provenance: Value = serde_json::from_str(PROVENANCE).unwrap();
        Catalog::parse(MODELING, PROVENANCE, provenance["source_sha"].as_str()).unwrap()
    }

    #[test]
    fn exact_pinned_reference_is_discoverable() {
        let c = matched();
        let index = c.authoring_index("index").unwrap();
        assert_eq!(index["revision"], c.revision);
        assert_eq!(index["step"], c.step);
        for category in index["categories"].as_array().unwrap() {
            let id = category["id"].as_str().unwrap();
            let rows = c.authoring_index(id).unwrap();
            assert_eq!(rows["operations"].as_array().unwrap().len() as u64,
                category["count"].as_u64().unwrap());
        }
        for row in &c.entries {
            let reply = c.authoring_lookup(&row.id).unwrap_or_else(|e| panic!("{}: {e}", row.id));
            assert_eq!(reply["status"], "matched");
            assert_eq!(reply["revision"], c.revision);
            let detail = &reply[if row.geometry { "geometry_type" } else { "operation" }];
            assert_eq!(detail["name"], row.name);
            if !row.geometry {
                assert_eq!(detail["id"], row.id);
                assert_eq!(detail["syntax"], row.syntax);
            }
            assert!(detail.get("evidence").is_none());
            if let Some(examples) = detail["examples"].as_array() {
                for example in examples {
                    assert!(example.get("expected").is_none());
                    assert!(example.get("expected_file").is_none());
                }
            }
        }
    }

    #[test]
    fn public_names_examples_and_ambiguity() {
        let c = matched();
        let operation = c.authoring_lookup("cbpf.Box").unwrap();
        assert_eq!(operation["operation"]["id"], "primitives3d.box");
        assert_eq!(operation, c.authoring_lookup("Box").unwrap());
        assert_eq!(operation, c.authoring_lookup("primitives3d.box").unwrap());
        assert!(operation["operation"]["examples"].as_array().unwrap().iter()
            .any(|e| e["code"].as_str().is_some_and(|code| code.contains("Box"))));
        assert_eq!(c.authoring_lookup("PlacedHole.move").unwrap()["operation"]["id"],
            "primitives3d.hole-move");
        assert_eq!(c.authoring_lookup("move").unwrap()["status"], "ambiguous");
        assert!(c.authoring_lookup("move").unwrap()["candidates"].as_array().unwrap().len() >= 2);
        assert_eq!(c.authoring_lookup("cbpf.Anchor").unwrap()["geometry_type"]["name"], "Anchor");
        assert!(c.authoring_index("shape2d/named-geometry").is_ok());
    }

    #[test]
    fn invalid_queries_and_unverified_identity_are_refused() {
        let c = matched();
        for name in ["", "../private", "cbpf.box", "not_a_real_operation", &"x".repeat(129)] {
            assert!(c.authoring_lookup(name).is_err(), "{name}");
        }
        for category in ["", "../private", "not_a_real_category", &"x".repeat(65)] {
            assert!(c.authoring_index(category).is_err(), "{category}");
        }
        assert!(bounded(json!({"data": "x".repeat(RESPONSE_LIMIT)})).is_err());
        assert!(Catalog::parse(MODELING, PROVENANCE, None).is_err());
        assert!(Catalog::parse(MODELING, PROVENANCE, Some("wrong")).is_err());
    }
}
