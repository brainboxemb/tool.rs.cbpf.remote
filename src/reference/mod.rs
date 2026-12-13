//! Shared, read-only CBPF reference over the exact upstream generated artifact.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const MODELING: &str = include_str!("modeling.json");
const PROVENANCE: &str = include_str!("provenance.json");

pub(crate) struct Entry {
    pub id: String,
    pub name: String,
    pub syntax: String,
    pub summary: String,
    pub categories: Vec<String>,
    pub geometry: bool,
    pub detail: Value,
}

pub(crate) struct Catalog {
    pub step: String,
    pub revision: String,
    categories: BTreeMap<String, String>,
    entries: Vec<Entry>,
}

static CATALOG: OnceLock<Result<Catalog, String>> = OnceLock::new();

impl Catalog {
    pub(crate) fn load() -> Result<&'static Self, &'static str> {
        CATALOG.get_or_init(|| Self::parse(MODELING, PROVENANCE, option_env!("CBPF_REFERENCE_REVISION")))
            .as_ref().map_err(String::as_str)
    }

    fn parse(modeling: &str, provenance: &str, revision: Option<&str>) -> Result<Self, String> {
        let provenance: Value = serde_json::from_str(provenance).map_err(|e| e.to_string())?;
        let source = required(&provenance, "source_sha")?;
        if provenance["schema"] != 1 || revision != Some(source.as_str()) {
            return Err("CBPF reference unavailable: source identity not verified or mismatched. Use the qualified build.".into());
        }
        let step = required(&provenance, "step")?;
        let mut data: Value = serde_json::from_str(modeling).map_err(|e| e.to_string())?;
        if data["schema"] != 1 || data["step"].as_str() != Some(step.as_str()) {
            return Err("API reference schema or step mismatch".into());
        }
        let Value::Array(operations) = data["operations"].take() else { return Err("Missing operations".into()); };
        let Value::Array(geometry) = data["geometry_types"].take() else { return Err("Missing geometry types".into()); };
        if provenance["operation_count"].as_u64() != Some(operations.len() as u64)
            || provenance["geometry_count"].as_u64() != Some(geometry.len() as u64) {
            return Err("Incomplete API reference".into());
        }
        let mut categories = BTreeMap::new();
        let mut entries = Vec::new();
        for detail in operations {
            let category_rows = detail["categories"].as_array().ok_or("Missing operation categories")?;
            let mut ids = Vec::new();
            for category in category_rows {
                let id = required(category, "id")?;
                let title = required(category, "title")?;
                if categories.get(&id).is_some_and(|existing| existing != &title) {
                    return Err("Conflicting category titles".into());
                }
                categories.insert(id.clone(), title);
                ids.push(id);
            }
            if ids.is_empty() { return Err("Missing operation category".into()); }
            entries.push(Entry { id: required(&detail, "id")?, name: required(&detail, "name")?,
                syntax: required(&detail, "syntax")?, summary: required(&detail, "summary")?,
                categories: ids, geometry: false, detail });
        }
        categories.insert("geometry".into(), "Geometry types".into());
        for detail in geometry {
            let name = required(&detail, "name")?;
            entries.push(Entry { id: format!("cbpf.{name}"), name: name.clone(),
                syntax: detail["constructor"].as_str().map(str::to_owned).unwrap_or_else(|| format!("cbpf.{name}")),
                summary: required(&detail, "description")?, categories: vec!["geometry".into()], geometry: true, detail });
        }
        if entries.iter().map(|e| &e.id).collect::<BTreeSet<_>>().len() != entries.len() {
            return Err("Duplicate API reference entry".into());
        }
        Ok(Self { step, revision: source, categories, entries })
    }

    pub(crate) fn categories(&self) -> impl Iterator<Item = (&str, &str)> {
        self.categories.iter().map(|(id, title)| (id.as_str(), title.as_str()))
    }

    pub(crate) fn search(&self, query: &str, category: Option<&str>) -> Vec<&Entry> {
        if query.chars().count() > 128 { return vec![]; }
        let query = query.trim().to_lowercase();
        let mut rows: Vec<_> = self.entries.iter()
            .filter(|row| category.is_none_or(|c| row.categories.iter().any(|id| id == c)))
            .filter_map(|row| rank(row, &query).map(|r| (r,row))).collect();
        rows.sort_by(|(a,l),(b,r)| a.cmp(b).then_with(|| l.id.cmp(&r.id)));
        rows.into_iter().map(|(_,row)| row).collect()
    }

    pub(crate) fn detail(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

fn required(row: &Value, key: &str) -> Result<String, String> {
    row[key].as_str().map(str::to_owned).ok_or_else(|| format!("Missing API reference {key}"))
}

fn rank(row: &Entry, query: &str) -> Option<u8> {
    if query.is_empty() { return Some(0); }
    let id = row.id.to_lowercase();
    let name = row.name.to_lowercase();
    if id == query || name == query { Some(0) }
    else if name.starts_with(query) || id.starts_with(query) { Some(1) }
    else if id.contains(query) || name.contains(query) || row.syntax.to_lowercase().contains(query)
        || row.summary.to_lowercase().contains(query)
        || row.categories.iter().any(|c| c.to_lowercase().contains(query)) { Some(2) }
    else { None }
}

// No production tool grant until the external Assistant is contained.
#[cfg(test)]
pub(crate) mod authoring;

#[cfg(test)]
mod tests {
    use super::*;
    fn matched() -> Catalog {
        let p: Value = serde_json::from_str(PROVENANCE).unwrap();
        Catalog::parse(MODELING, PROVENANCE, p["source_sha"].as_str()).unwrap()
    }
    #[test]
    fn exact_upstream_catalog_and_ambiguous_search() {
        let c = matched();
        assert_eq!(c.step, "step0157");
        assert_eq!(c.entries.iter().filter(|e| !e.geometry).count(), 174);
        assert_eq!(c.entries.iter().filter(|e| e.geometry).count(), 11);
        assert_eq!(c.entries.len(), 185);
        assert!(c.detail("cbpf.ConstructionPlane").unwrap().geometry);
        let draft = c.detail("features.draft").unwrap();
        assert_eq!(draft.syntax, "shape.draft(angle_deg, *, faces, neutral_plane, pull=None)");
        assert_eq!(draft.detail["examples"].as_array().unwrap().len(), 2);
        assert!(draft.detail["parameters"].as_array().unwrap().iter().any(|p| p["name"] == "faces" && p["type"].as_str().is_some_and(|t| t.contains("SegmentReference"))));
        assert!(c.search("draft", None).iter().any(|e| e.id == "features.draft"));
        let repeat = c.detail("features.shape-linear-pattern").unwrap();
        assert!(repeat.detail["description"].as_str().unwrap().contains("Drafted joins"));
        let mirror = c.detail("transformations.mirror").unwrap();
        assert!(mirror.detail["description"].as_str().unwrap().contains("direct drafted cut"));
        let rows = c.search("BoX", None);
        assert_eq!(rows[0].id, "primitives3d.box");
        let entry = c.detail("primitives3d.box").unwrap();
        assert_eq!(entry.syntax, "Box(length, width, height, *, anchor=Anchor.CENTER, name=None)");
        assert!(!entry.detail["examples"].as_array().unwrap().is_empty());
        assert!(c.search("move", None).iter().filter(|e| e.name == "move").count() >= 2);
        assert!(c.search("Box", Some("geometry")).iter().all(|e| e.geometry));
        assert!(c.detail("cbpf.Anchor").unwrap().geometry);
        assert!(c.detail("../private").is_none());
        assert!(c.search(&"x".repeat(129), None).is_empty());
    }
    #[test]
    fn unknown_or_mismatched_identity_does_not_expose_entries() {
        assert!(Catalog::parse(MODELING, PROVENANCE, None).is_err());
        assert!(Catalog::parse(MODELING, PROVENANCE, Some("wrong")).is_err());
    }
}
