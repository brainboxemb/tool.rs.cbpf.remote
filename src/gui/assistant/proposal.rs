//! UI-owned source proposals. No editor mutation, file access or CAD authority.
//! Reuses the previous Remote's one-pending-review and exact-source ownership rules.
use super::fences;
use super::super::editor::{Editor, RunSource};
use crate::assistant::{Phase, connection::{Snapshot, Turn}};
use std::collections::BTreeMap;

struct Candidate {
    approval_id: u64,
    turn: u64,
    section: usize,
    replacement: String,
}

pub(super) struct Review<'a> {
    pub approval_id: u64,
    pub turn: u64,
    pub section: usize,
    pub original: &'a str,
    pub replacement: &'a str,
    pub current: bool,
}

#[derive(Default)]
pub(super) struct Proposals {
    sources: BTreeMap<u64, RunSource>,
    pending: Option<Candidate>,
    next_approval: u64,
}

impl Proposals {
    /// This ID comes from a locally accepted command acknowledgement.
    pub(super) fn bind(&mut self, id: u64, source: RunSource, snapshot: &Snapshot) {
        if snapshot.turns.iter().any(|turn| turn.id == id) {
            self.sources.entry(id).or_insert(source);
        }
        self.reconcile(snapshot);
    }

    pub(super) fn reconcile(&mut self, snapshot: &Snapshot) {
        self.sources.retain(|id, _| snapshot.turns.iter().any(|turn| turn.id == *id));
        if self.pending.as_ref().is_some_and(|p| !self.sources.contains_key(&p.turn)) {
            self.pending = None;
        }
    }

    fn eligible(&self, turn: &Turn, editor: &Editor) -> bool {
        turn.finished.is_some() && turn.completion.as_ref().is_some_and(|c| c.normal())
            && self.sources.get(&turn.id).is_some_and(|source| editor.matches_run(source))
    }

    pub(super) fn can_select(&self, turn: &Turn, editor: &Editor, ready: bool) -> bool {
        ready && self.pending.is_none() && self.eligible(turn, editor)
    }

    pub(super) fn select(&mut self, snapshot: &Snapshot, editor: &Editor, id: u64, section: usize) -> Result<(), String> {
        self.reconcile(snapshot);
        if self.pending.is_some() { return Err("Dismiss the pending source proposal first.".into()); }
        if snapshot.phase != Phase::Ready { return Err("Assistant is not ready.".into()); }
        let turn = snapshot.turns.iter().find(|t| t.id == id).ok_or("Assistant turn no longer retained")?;
        if !self.eligible(turn, editor) {
            return Err("The finished turn is not bound to the current source.".into());
        }
        let answer = turn.answer_text();
        let parts = fences::sections(&answer);
        let replacement = parts.get(section).and_then(fences::Section::python)
            .ok_or("Select a complete Python code block")?;
        if replacement.trim().is_empty() { return Err("Proposed source is empty.".into()); }
        crate::model_run::validate_source(replacement)?;
        // The entire response is already limited by the Assistant session.
        // Never truncate the selected code or interpret it as instructions.
        let approval_id = self.next_approval.checked_add(1).ok_or("Proposal identifiers exhausted")?;
        self.next_approval = approval_id;
        self.pending = Some(Candidate { approval_id, turn: id, section, replacement: replacement.to_owned() });
        Ok(())
    }

    pub(super) fn review(&self, editor: &Editor) -> Option<Review<'_>> {
        let pending = self.pending.as_ref()?;
        let source = self.sources.get(&pending.turn)?;
        Some(Review { approval_id: pending.approval_id, turn: pending.turn, section: pending.section, original: source.text(),
            replacement: &pending.replacement, current: editor.matches_run(source) })
    }

    /// One local approval, consumed before synchronous workbench dispatch.
    pub(super) fn take_approved(&mut self, snapshot: &Snapshot, editor: &Editor, approval_id: u64)
        -> Result<(RunSource, String), String>
    {
        self.reconcile(snapshot);
        if snapshot.phase != Phase::Ready { return Err("Assistant is not ready.".into()); }
        let pending = self.pending.as_ref().ok_or("No pending source proposal")?;
        if pending.approval_id != approval_id { return Err("Source proposal changed.".into()); }
        let turn = snapshot.turns.iter().find(|t| t.id == pending.turn).ok_or("Assistant turn no longer retained")?;
        if !self.eligible(turn, editor) { return Err("The active source changed before approval.".into()); }
        let pending = self.pending.take().expect("checked proposal");
        let source = self.sources.remove(&pending.turn).expect("checked source");
        Ok((source, pending.replacement))
    }

    pub(super) fn dismiss(&mut self) { self.pending = None; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::{Completion, Event};
    use std::time::Instant;

    fn turn(id: u64, answer: &str, reason: &str, cancelled: bool) -> Turn {
        Turn { id, user:"same question".into(), events:vec![Event::Text(answer.into()), Event::Ended],
            started:Instant::now(), finished:Some(Instant::now()),
            completion:Some(Completion { stop_reason:reason.into(), locally_cancelled:cancelled }) }
    }
    fn ready(turns: Vec<Turn>) -> Snapshot {
        let mut snapshot = Snapshot::default();
        snapshot.phase = Phase::Ready;
        snapshot.turns = turns;
        snapshot
    }

    #[test]
    fn exact_turn_binding_and_one_pending_candidate() {
        let mut editor = Editor::default();
        editor.set_text("first source".into());
        let snapshot = ready(vec![
            turn(2, "```python\nfirst\n```", "end_turn", false),
            turn(5, "```python\nsecond A\n```\n```py\nsecond B\n```", "end_turn", false),
        ]);
        let mut proposals = Proposals::default();
        proposals.bind(2, editor.capture_source(), &snapshot);
        editor.set_text("second source".into());
        proposals.bind(5, editor.capture_source(), &snapshot);
        assert!(proposals.select(&snapshot, &editor, 2, 0).is_err());
        proposals.select(&snapshot, &editor, 5, 1).unwrap();
        let review = proposals.review(&editor).unwrap();
        assert_eq!((review.turn, review.section, review.original, review.replacement, review.current),
            (5, 1, "second source", "second B\n", true));
        assert!(proposals.select(&snapshot, &editor, 5, 0).is_err());
        assert_eq!(proposals.review(&editor).unwrap().replacement, "second B\n");
        assert_eq!(editor.text(), "second source");
        proposals.dismiss();
        assert!(proposals.review(&editor).is_none());
        proposals.select(&snapshot, &editor, 5, 0).unwrap();
        assert_eq!(proposals.review(&editor).unwrap().replacement, "second A\n");
    }

    #[test]
    fn nonnormal_incomplete_unbound_or_invalid_blocks_refused() {
        let editor = Editor::default();
        let mut proposals = Proposals::default();
        let mut snapshot = ready(vec![
            turn(1, "```python\nx\n```", "end_turn", false),
            turn(2, "```python\nx\n```", "end_turn", true),
            turn(3, "```python\nx\n```", "max_tokens", false),
            turn(4, "```python\nx", "end_turn", false),
            turn(5, "```sh\nx\n```", "end_turn", false),
            turn(6, "```python\n\0\n```", "end_turn", false),
            turn(7, "```python\n \n```", "end_turn", false),
            turn(8, "```python\nx\n```", "end_turn", false),
        ]);
        snapshot.turns[7].finished = None;
        snapshot.turns[7].completion = None;
        for id in 2..=8 { proposals.bind(id, editor.capture_source(), &snapshot); }
        for id in 1..=8 { assert!(proposals.select(&snapshot, &editor, id, 0).is_err(), "accepted {id}"); }
        assert!(proposals.review(&editor).is_none());
    }

    #[test]
    fn approval_is_exact_one_shot_and_stale_refused() {
        let mut editor = Editor::default();
        editor.set_text("original".into());
        let snapshot = ready(vec![turn(3, "```py\nreplacement\n```", "end_turn", false)]);
        let mut proposals = Proposals::default();
        proposals.bind(3, editor.capture_source(), &snapshot);
        proposals.select(&snapshot, &editor, 3, 0).unwrap();
        let id = proposals.review(&editor).unwrap().approval_id;
        assert!(proposals.take_approved(&snapshot, &editor, id + 1).is_err());
        editor.set_text("changed".into());
        assert!(proposals.take_approved(&snapshot, &editor, id).is_err());
        editor.set_text("original".into());
        assert!(proposals.take_approved(&snapshot, &editor, id).is_err());
        proposals.dismiss();
        assert!(proposals.select(&snapshot, &editor, 3, 0).is_err());
        let snapshot = ready(vec![turn(4, "```py\nreplacement\n```", "end_turn", false)]);
        proposals.bind(4, editor.capture_source(), &snapshot);
        proposals.select(&snapshot, &editor, 4, 0).unwrap();
        let fresh_id = proposals.review(&editor).unwrap().approval_id;
        assert_ne!(fresh_id, id);
        let (source, replacement) = proposals.take_approved(&snapshot, &editor, fresh_id).unwrap();
        assert!(editor.matches_run(&source));
        assert_eq!(replacement, "replacement\n");
        assert_eq!(editor.text(), "original");
        assert!(proposals.take_approved(&snapshot, &editor, fresh_id).is_err());
        assert!(proposals.select(&snapshot, &editor, 4, 0).is_err());
    }

    #[test]
    fn changed_or_closed_source_and_evicted_turn_are_not_applicable() {
        let mut editor = Editor::default();
        let original = editor.active_id();
        editor.set_text("source".into());
        let snapshot = ready(vec![turn(3, "```py\nreplacement\n```", "end_turn", false)]);
        let mut proposals = Proposals::default();
        proposals.bind(3, editor.capture_source(), &snapshot);
        proposals.select(&snapshot, &editor, 3, 0).unwrap();
        editor.new_buffer().unwrap();
        assert!(!proposals.review(&editor).unwrap().current);
        editor.select(original).unwrap();
        assert!(proposals.review(&editor).unwrap().current);
        editor.set_text("changed".into());
        assert!(!proposals.review(&editor).unwrap().current);
        proposals.dismiss();
        assert!(proposals.select(&snapshot, &editor, 3, 0).is_err());
        editor.set_text("source".into());
        assert!(proposals.select(&snapshot, &editor, 3, 0).is_err());
        let snapshot = ready(vec![turn(4, "```py\nreplacement\n```", "end_turn", false)]);
        proposals.bind(4, editor.capture_source(), &snapshot);
        proposals.select(&snapshot, &editor, 4, 0).unwrap();
        editor.close_tab(original, true).unwrap();
        assert!(!proposals.review(&editor).unwrap().current);
        proposals.reconcile(&ready(vec![]));
        assert!(proposals.review(&editor).is_none());
        assert!(proposals.sources.is_empty());
    }
}
