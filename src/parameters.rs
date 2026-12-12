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
        const PREFIX: &str = "CAD document or revision changed during parameter read";
        if document.is_empty() {
            return Err(format!("{PREFIX}: missing target document"));
        }
        let before_matches = before["document_id"].as_str() == Some(document);
        let after_matches = after["document_id"].as_str() == Some(document);
        if !before_matches || !after_matches {
            return Err(format!("{PREFIX}: target mismatch (before matches: {before_matches}, after matches: {after_matches})"));
        }
        let revision = before["revision"].as_u64()
            .ok_or_else(|| format!("{PREFIX}: invalid revision before read"))?;
        let after_revision = after["revision"].as_u64()
            .ok_or_else(|| format!("{PREFIX}: invalid revision after read"))?;
        if revision != after_revision {
            return Err(format!("{PREFIX}: revision before {revision}, after {after_revision}"));
        }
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
    fn mismatch_diagnostic_identifies_failed_observation_without_raw_ids() {
        let wrong = json!({"document_id":"untrusted-id","revision":8});
        let invalid = json!({"document_id":"generated","revision":"not numeric"});
        let changed = json!({"document_id":"generated","revision":9});
        for (target, before, after, reason) in [
            ("", revision(), revision(), "missing target document"),
            ("generated", wrong.clone(), revision(), "before matches: false, after matches: true"),
            ("generated", revision(), wrong.clone(), "before matches: true, after matches: false"),
            ("generated", wrong.clone(), wrong, "before matches: false, after matches: false"),
            ("generated", invalid.clone(), revision(), "invalid revision before read"),
            ("generated", revision(), invalid, "invalid revision after read"),
            ("generated", revision(), changed, "revision before 8, after 9"),
        ] {
            let error = Snapshot::from_observation(target,&before,table(),&after).unwrap_err();
            assert!(error.starts_with("CAD document or revision changed during parameter read"));
            assert!(error.contains(reason), "{error}");
            assert!(!error.contains("untrusted-id"));
            assert!(!error.contains("not numeric"));
        }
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

/// Immutable draft request, bound to the exact observed generated document.
#[derive(Debug)]
pub struct EditRequest {
    pub document_id: String,
    pub revision: u64,
    table: Value,
    pub changes: BTreeMap<String, f64>,
}

fn near(a: f64, b: f64) -> bool {
    (a-b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1.0)
}

fn healthy(snapshot: &Snapshot) -> bool {
    snapshot.table["cycles"].as_array().is_some_and(Vec::is_empty)
        && snapshot.table["parameters"].as_array().is_some_and(|rows|
            rows.iter().all(|row| row.get("error").is_some_and(Value::is_null)))
}

impl Draft {
    pub fn prepare(&self, snapshot: &Snapshot) -> Result<EditRequest, String> {
        if self.pending.is_empty() || self.binding.as_ref() != Some(&(snapshot.document_id.clone(), snapshot.revision)) {
            return Err("No pending changes for this document revision".into());
        }
        let request = EditRequest { document_id: snapshot.document_id.clone(), revision: snapshot.revision,
            table: snapshot.table.clone(), changes: self.pending.clone() };
        request.verify_before(snapshot)?;
        Ok(request)
    }
}

impl EditRequest {
    pub fn verify_before(&self, current: &Snapshot) -> Result<(), String> {
        if current.document_id != self.document_id || current.revision != self.revision || current.table != self.table {
            return Err("CAD document or parameters changed; Run again before applying edits".into());
        }
        if self.changes.is_empty() || !healthy(current) {
            return Err("Parameter draft is empty or the confirmed table contains errors".into());
        }
        for (name, value) in &self.changes {
            if !value.is_finite() || !current.rows.iter().any(|row| row.name == *name && row.editable_value.is_some()) {
                return Err(format!("Parameter is not an independent numeric input: {name}"));
            }
        }
        Ok(())
    }

    /// Compare only named parameter inputs; the CAD engine owns feature parameters
    /// and recomputation. Preserve all earlier confirmed literal overrides.
    fn compare_named(&self, current: &Snapshot, observed: &Snapshot, final_values: bool)
        -> Result<BTreeMap<String, f64>, String> {
        if observed.document_id == current.document_id || !healthy(observed) {
            return Err("Expected a distinct generated document with a valid parameter table".into());
        }
        if current.rows.iter().filter(|row| row.named).count() != observed.rows.iter().filter(|row| row.named).count() {
            return Err("Generated named parameter count changed".into());
        }
        let mut batch = BTreeMap::new();
        for row in current.rows.iter().filter(|row| row.named) {
            let actual = observed.rows.iter().find(|r| r.named && r.name == row.name)
                .ok_or_else(|| format!("Generated document lacks parameter {}", row.name))?;
            if row.unit != actual.unit {
                return Err(format!("Parameter unit changed: {}", row.name));
            }
            match (row.editable_value, actual.editable_value) {
                (Some(confirmed), Some(value)) => {
                    let desired = self.changes.get(&row.name).copied().unwrap_or(confirmed);
                    if !near(value, desired) {
                        if final_values { return Err(format!("Parameter value not confirmed: {}", row.name)); }
                        batch.insert(row.name.clone(), desired);
                    }
                }
                (None, None) if row.expression == actual.expression => {}
                _ => return Err(format!("Parameter expression or editability changed: {}", row.name)),
            }
        }
        Ok(batch)
    }

    pub fn batch(&self, current: &Snapshot, generated: &Snapshot) -> Result<BTreeMap<String, f64>, String> {
        self.verify_before(current)?;
        self.compare_named(current, generated, false)
    }

    pub fn verify_after(&self, current: &Snapshot, actual: &Snapshot) -> Result<(), String> {
        self.verify_before(current)?;
        self.compare_named(current, actual, true)?;
        Ok(())
    }
}

pub fn verify_change_reply(reply: &Value, batch: &BTreeMap<String, f64>) -> Result<(), String> {
    let errors = reply["errors"].as_array().ok_or("Missing parameter rebuild errors")?;
    if !errors.is_empty() { return Err(format!("Parameter rebuild reported errors: {errors:?}")); }
    let changed = reply["changed"].as_object().ok_or("Missing changed parameter values")?;
    if changed.len() != batch.len() || !batch.keys().all(|name|
        changed.get(name).and_then(Value::as_f64).is_some_and(f64::is_finite)) {
        return Err("Parameter rebuild did not confirm every requested name".into());
    }
    Ok(())
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    use serde_json::json;

    fn snapshot(id: &str, rev: u64, width: f64, wall: f64, inner_expression: &str) -> Snapshot {
        let row = |name: &str, expression: String, value: f64, uses: Value| json!({
            "name":name,"expression":expression,"unit":"mm","value":value,"display_value":value,
            "source":"user","error":null,"comment":"","favorite":false,"uses":uses,"used_by":[]
        });
        let table = json!({"count":3,"cycles":[],"parameters":[
            row("width",width.to_string(),width,json!([])),
            row("wall",wall.to_string(),wall,json!([])),
            row("inner",inner_expression.into(),width-2.0*wall,json!(["width","wall"]))]});
        let revision = json!({"document_id":id,"revision":rev});
        Snapshot::from_observation(id,&revision,table,&revision).unwrap()
    }

    #[test]
    fn repeated_apply_carries_forward_literal_values_and_preserves_derived_expression() {
        let current = snapshot("old",8,90.0,4.0,"width-2*wall");
        let generated = snapshot("new",10,80.0,3.0,"width-2*wall");
        let mut draft = Draft::default();
        draft.set(&current,"wall",5.0).unwrap();
        let request = draft.prepare(&current).unwrap();
        let batch = request.batch(&current,&generated).unwrap();
        assert_eq!(batch,BTreeMap::from([("wall".into(),5.0),("width".into(),90.0)]));
        assert!(request.verify_after(&current,&snapshot("new",11,90.0,5.0,"width-2*wall")).is_ok());
        assert!(request.verify_after(&current,&generated).is_err());
        assert!(request.batch(&current,&snapshot("new",10,80.0,3.0,"width-wall")).is_err());
        assert!(request.verify_before(&snapshot("old",9,90.0,4.0,"width-2*wall")).is_err());
        assert!(request.verify_before(&snapshot("old",8,91.0,4.0,"width-2*wall")).is_err());
        assert!(verify_change_reply(&json!({"changed":{"wall":5,"width":90},"errors":[]}),&batch).is_ok());
        assert!(verify_change_reply(&json!({"changed":{"wall":5},"errors":[]}),&batch).is_err());
        assert!(verify_change_reply(&json!({"changed":{"wall":5,"width":90},"errors":[{"feature":"Box","error":"failed"}]}),&batch).is_err());
    }
}
