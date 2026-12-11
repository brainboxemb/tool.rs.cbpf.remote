//! Fresh application-owned target document and independent inspection.

use cbpf_remote_control::{Connection, RequestState};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub(super) fn command(
    client: &mut Connection, name: &str, params: Value, document: Option<&str>,
    deadline: Instant, stop: &AtomicBool, write: bool,
) -> Result<Value, String> {
    if stop.load(Ordering::Acquire) {
        return Err(format!("{name}: worker stopping [NotSent]"));
    }
    let budget = deadline.saturating_duration_since(Instant::now())
        .min(if write { Duration::from_secs(10) } else { client.read_timeout() });
    if budget.is_zero() {
        return Err(format!("{name}: model deadline expired [NotSent]"));
    }
    client.execute_request(name, params, document, budget).map_err(|error| {
        let uncertainty = if write && error.state == RequestState::PossiblySent {
            "; write outcome uncertain"
        } else { "" };
        format!("{name} [{:?}{uncertainty}]: {}", error.state, error.error)
    })
}

/// Guest requests use the explicit empty folder/document scope. No fallback.
pub(super) fn scoped_command(
    client: &mut Connection, name: &str, params: Value, document: &str,
    deadline: Instant, stop: &AtomicBool,
) -> Result<Value, String> {
    if stop.load(Ordering::Acquire) {
        return Err(format!("{name}: worker stopping [NotSent]"));
    }
    let budget = deadline.saturating_duration_since(Instant::now()).min(Duration::from_secs(10));
    if budget.is_zero() {
        return Err(format!("{name}: model deadline expired [NotSent]"));
    }
    client.execute_scoped_request(name, params, document, budget).map_err(|error| {
        let uncertainty = if error.state == RequestState::PossiblySent { "; write outcome uncertain" } else { "" };
        format!("{name} [{:?}{uncertainty}]: {}", error.state, error.error)
    })
}

fn identifiers(client: &Connection, inventory: &Value) -> Result<BTreeSet<String>, String> {
    let rows = inventory["documents"].as_array().ok_or("Invalid document list")?;
    let mut ids = BTreeSet::new();
    for row in rows {
        let id = row["document_id"].as_str().filter(|id| client.is_safe_identifier(id))
            .ok_or("Invalid document identity")?;
        if !ids.insert(id.to_owned()) {
            return Err("Duplicate document identity".into());
        }
    }
    Ok(ids)
}

pub(super) struct NewDocument {
    pub(super) id: String,
    before: BTreeSet<String>,
    original: Option<String>,
}

impl NewDocument {
    /// Create a distinct empty tab before the first accepted native write.
    pub(super) fn create(
        client: &mut Connection, deadline: Instant, stop: &AtomicBool,
    ) -> Result<Self, String> {
        let inventory = command(client, "document.list", json!({}), None, deadline, stop, false)?;
        let before = identifiers(client, &inventory)?;
        let original = match inventory["active_document_id"].as_str() {
            Some(id) if before.contains(id) && client.is_safe_identifier(id) => Some(id.to_owned()),
            None if inventory["start_page"] == true => None,
            _ => return Err("Invalid active document before Run".into()),
        };
        let created = command(client, "file.new", json!({"name": "CBPF Model", "new_tab": true}),
            None, deadline, stop, true)?;
        let id = created["document_id"].as_str().filter(|id| client.is_safe_identifier(id))
            .ok_or("file.new: invalid new document identity; write outcome uncertain")?;
        if before.contains(id) {
            return Err("file.new: returned existing document; write outcome uncertain".into());
        }
        let blank = command(client, "inspect.measure", json!({}), Some(id), deadline, stop, false)
            .map_err(|error| format!("document {id}: {error}"))?;
        if blank["body_count"].as_u64() != Some(0)
            || blank["bodies"].as_array().is_none_or(|bodies| !bodies.is_empty()) {
            return Err(format!("document {id}: new target is not empty"));
        }
        let stage = Self { id: id.into(), before, original };
        // file.new activates the stage. Restore the original document before
        // forwarding any guest command, as verified in I058. On a start page
        // with no active document the new unsaved tab may remain visible.
        if let Some(original) = &stage.original {
            command(client, "document.activate", json!({"document_id":original}),
                None, deadline, stop, true)?;
        }
        let active = stage.original.as_deref().unwrap_or(&stage.id);
        stage.verify_inventory(client, deadline, stop, active)?;
        Ok(stage)
    }

    /// Inspect actual geometry and verify the target remains a new unsaved tab.
    /// Expected fixture dimensions belong to the independent verifier.
    pub(super) fn finish(
        &self, client: &mut Connection, deadline: Instant, stop: &AtomicBool,
    ) -> Result<Value, String> {
        let measured = command(client, "inspect.measure", json!({}), Some(self.id.as_str()), deadline, stop, false)?;
        let bodies = measured["bodies"].as_array()
            .ok_or("Missing measured bodies")?;
        if measured["body_count"].as_u64() != Some(bodies.len() as u64) {
            return Err("Inconsistent measured body inventory".into());
        }
        self.verify_inventory(client, deadline, stop, self.original.as_deref().unwrap_or(&self.id))?;
        command(client, "document.activate", json!({"document_id": self.id}),
            None, deadline, stop, true)?;
        self.verify_inventory(client, deadline, stop, &self.id)?;
        Ok(measured)
    }

    fn verify_inventory(&self, client: &mut Connection, deadline: Instant, stop: &AtomicBool,
                        expected_active: &str) -> Result<(), String> {
        let inventory = command(client, "document.list", json!({}), None, deadline, stop, false)?;
        let ids = identifiers(client, &inventory)?;
        let mut expected = self.before.clone();
        expected.insert(self.id.clone());
        if ids != expected || inventory["active_document_id"].as_str() != Some(expected_active)
            || inventory["start_page"] != false
            || !inventory["documents"].as_array().unwrap().iter().any(|row|
                row["document_id"].as_str() == Some(self.id.as_str())
                && row.get("path").is_some_and(Value::is_null)) {
            return Err("Separate unsaved stage or active document changed".into());
        }
        Ok(())
    }
}
