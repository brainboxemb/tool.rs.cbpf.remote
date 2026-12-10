//! Confirmed native parameter observations and local pending numeric edits.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct Row {
    pub name: String,
    pub expression: String,
    pub value: String,
    pub unit: String,
    pub comment: String,
    pub used_by: String,
    pub named: bool,
    pub favorite: bool,
    pub editable_value: Option<f64>,
}

#[derive(Debug)]
pub struct Snapshot {
    pub document_id: String,
    pub revision: u64,
    pub table: Value,
    pub rows: Vec<Row>,
}

fn field(row: &Value, key: &str) -> Result<String, String> {
    row[key].as_str().map(str::to_owned).ok_or_else(|| format!("Invalid parameter {key}"))
}

fn names(row: &Value, key: &str) -> Result<Vec<String>, String> {
    row[key].as_array().ok_or_else(|| format!("Invalid parameter {key}"))?.iter()
        .map(|name| name.as_str().map(str::to_owned).ok_or_else(|| format!("Invalid parameter {key}"))).collect()
}

fn literal_matches(expression: &str, unit: &str, value: f64) -> bool {
    let literal = expression.trim();
    let numeric = if unit.is_empty() { literal } else {
        literal.strip_suffix(unit).map(str::trim).unwrap_or(literal)
    };
    numeric.parse::<f64>().ok().filter(|v| v.is_finite())
        .is_some_and(|v| (v-value).abs() <= 1e-9 * v.abs().max(value.abs()).max(1.0))
}

impl Snapshot {
    pub fn from_observation(document: &str, before: &Value, table: Value, after: &Value) -> Result<Self, String> {
        if document.is_empty() || before["document_id"] != document || after["document_id"] != document
            || before["revision"].as_u64().is_none() || before["revision"] != after["revision"] {
            return Err("CAD document or revision changed during parameter read".into());
        }
        let revision = before["revision"].as_u64().unwrap();
        let items = table["parameters"].as_array().ok_or("Missing parameter rows")?;
        if table["count"].as_u64() != Some(items.len() as u64) || !table["cycles"].is_array() {
            return Err("Invalid parameter table metadata".into());
        }
        let mut seen = BTreeSet::new();
        let mut rows = Vec::with_capacity(items.len());
        for item in items {
            let name = field(item, "name")?;
            if name.trim().is_empty() || !seen.insert(name.clone()) {
                return Err("Blank or duplicate parameter name".into());
            }
            let expression = field(item, "expression")?;
            let unit = field(item, "unit")?;
            let named = match item["source"].as_str() {
                Some("user") => true,
                Some("feature" | "sketch" | "driven") => false,
                _ => return Err("Unknown parameter source".into()),
            };
            let favorite = item["favorite"].as_bool().ok_or("Invalid parameter favorite")?;
            let uses = names(item, "uses")?;
            let used_by = names(item, "used_by")?.join(", ");
            let comment = field(item, "comment")?;
            let display = item["display_value"].as_f64().filter(|v| v.is_finite());
            let error = item.get("error").ok_or("Missing parameter error field")?;
            let value = if let Some(error) = error.as_str() { format!("Error: {error}") }
                else if !error.is_null() { return Err("Invalid parameter error".into()); }
                else if let Some(text) = item["text"].as_str() { text.to_owned() }
                else { display.map(|v| v.to_string()).unwrap_or_else(|| "—".into()) };
            let editable_value = display.filter(|v| named && error.is_null() && uses.is_empty()
                && item.get("read_only").is_none_or(|v| v == false) && unit != "text"
                && literal_matches(&expression, &unit, *v));
            rows.push(Row { name, expression, value, unit, comment, used_by, named, favorite, editable_value });
        }
        Ok(Self { document_id: document.into(), revision, table, rows })
    }

    pub fn observation(&self) -> Value {
        serde_json::json!({"document_id":self.document_id,"revision":self.revision,"table":self.table})
    }
}

#[derive(Default)]
pub struct Draft {
    pending: BTreeMap<String, f64>,
    binding: Option<(String, u64)>,
}

impl Draft {
    pub fn pending(&self) -> &BTreeMap<String, f64> { &self.pending }
    pub fn dirty(&self) -> bool { !self.pending.is_empty() }
    pub fn revert(&mut self) { self.pending.clear(); self.binding = None; }
    pub fn set(&mut self, snapshot: &Snapshot, name: &str, value: f64) -> Result<(), String> {
        if self.binding.as_ref().is_some_and(|(id, rev)| id != &snapshot.document_id || *rev != snapshot.revision) {
            return Err("Draft belongs to another CAD document or revision".into());
        }
        let confirmed = snapshot.rows.iter().find(|row| row.name == name)
            .and_then(|row| row.editable_value).ok_or("Not an independent numeric user parameter")?;
        if !value.is_finite() { return Err("Parameter must be finite".into()); }
        if value == confirmed { self.pending.remove(name); }
        else { self.pending.insert(name.into(), value); }
        self.binding = self.dirty().then(|| (snapshot.document_id.clone(), snapshot.revision));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn revision() -> Value { json!({"document_id":"generated","revision":8}) }
    fn table() -> Value { json!({"count":3,"cycles":[],"parameters":[
        {"name":"w","expression":"60 mm","unit":"mm","display_value":60,"source":"user","error":null,
         "comment":"","favorite":true,"uses":[],"used_by":["inner"]},
        {"name":"inner","expression":"w/2","unit":"mm","display_value":30,"source":"user","error":null,
         "comment":"","favorite":false,"uses":["w"],"used_by":[]},
        {"name":"d1","expression":"10","unit":"mm","display_value":10,"source":"driven","error":null,
         "comment":"","favorite":false,"uses":[],"used_by":[]}]}) }
    #[test]
    fn stable_observation_and_pending_edits_leave_confirmed_values_unchanged() {
        let snapshot = Snapshot::from_observation("generated",&revision(),table(),&revision()).unwrap();
        assert_eq!(snapshot.rows.len(),3);
        assert_eq!(snapshot.rows[0].editable_value,Some(60.0));
        assert_eq!(snapshot.rows[1].editable_value,None);
        assert_eq!(snapshot.rows[2].editable_value,None);
        let mut draft = Draft::default();
        for name in ["inner","d1","unknown"] { assert!(draft.set(&snapshot,name,80.0).is_err()); }
        assert!(draft.set(&snapshot,"w",f64::NAN).is_err());
        draft.set(&snapshot,"w",80.0).unwrap();
        assert_eq!(draft.pending()["w"],80.0);
        assert_eq!(snapshot.table,table());
        let next = json!({"document_id":"generated","revision":9});
        let stale = Snapshot::from_observation("generated",&next,table(),&next).unwrap();
        assert!(draft.set(&stale,"w",90.0).is_err());
        draft.set(&snapshot,"w",60.0).unwrap();
        assert!(!draft.dirty());
        draft.set(&snapshot,"w",80.0).unwrap();
        draft.revert();
        assert!(!draft.dirty());
    }
    #[test]
    fn stale_wrong_and_malformed_observations_are_refused() {
        for after in [json!({"document_id":"other","revision":8}),json!({"document_id":"generated","revision":9}),json!({})] {
            assert!(Snapshot::from_observation("generated",&revision(),table(),&after).is_err());
        }
        let mut bad = table();
        bad["parameters"][1]["name"] = json!("w");
        assert!(Snapshot::from_observation("generated",&revision(),bad,&revision()).is_err());
        let mut bad = table();
        bad["count"] = json!(2);
        assert!(Snapshot::from_observation("generated",&revision(),bad,&revision()).is_err());
    }
}
