//! Workbench diagnostics state and rendering. No CAD requests are issued here.
use cbpf_remote_control::TraceSnapshot;
use eframe::egui;
use std::collections::VecDeque;

const LIMIT: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab { Problems, #[default] Output, Communication, Parameters, Runs }

pub(super) struct Dock {
    pub(super) selected: Tab,
    pub(super) expanded: bool,
    pub(super) trace: TraceSnapshot,
    output: VecDeque<String>,
    problems: VecDeque<String>,
}

impl Default for Dock {
    fn default() -> Self {
        Self { selected: Tab::Output, expanded: true, trace: TraceSnapshot::default(),
            output: VecDeque::new(), problems: VecDeque::new() }
    }
}

fn append(log: &mut VecDeque<String>, text: String) {
    if log.len() == LIMIT { log.pop_front(); }
    log.push_back(text.chars().take(2048).collect());
}

impl Dock {
    pub(super) fn record(&mut self, action: &str, detail: &str, error: bool) {
        let line = format!("{action}: {detail}");
        append(&mut self.output, line.clone());
        if error {
            append(&mut self.problems, line);
            self.selected = Tab::Problems;
            self.expanded = true;
        }
    }

    pub(super) fn problem_count(&self) -> usize { self.problems.len() }

    pub(super) fn select(&mut self, tab: Tab) {
        self.selected = tab;
        self.expanded = true;
    }

    pub(super) fn problem_text(&self) -> String {
        self.problems.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    pub(super) fn output_text(&self) -> String {
        self.output.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    pub(super) fn communication_text(&self) -> String {
        let mut lines = vec!["Action | Request | Operation | Outcome | Duration (ms)".to_owned()];
        if self.trace.omitted > 0 { lines.push(format!("{} older exchanges omitted", self.trace.omitted)); }
        lines.extend(self.trace.rows.iter().map(|row| format!("{} | {} | {} | {} | {:.3}",
            row.action_id, row.request_id, row.operation, row.status.label(), row.elapsed.as_secs_f64()*1000.0)));
        lines.join("\n")
    }

    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Diagnostics");
            for (tab, label) in [(Tab::Problems, format!("Problems ({})", self.problem_count())),
                (Tab::Output, "Output".into()), (Tab::Communication, "Communication".into()), (Tab::Parameters, "Parameters".into()), (Tab::Runs, "Runs".into())] {
                if ui.selectable_label(self.selected == tab, label).clicked() { self.select(tab); }
            }
            if ui.button(if self.expanded { "Collapse" } else { "Expand" }).clicked() {
                self.expanded = !self.expanded;
            }
        });
    }

    pub(super) fn clear_local(&mut self) {
        match self.selected {
            Tab::Problems => self.problems.clear(),
            Tab::Output => self.output.clear(),
            Tab::Communication | Tab::Parameters | Tab::Runs => {}
        }
    }

    pub(super) fn draw_communication(&self, ui: &mut egui::Ui) {
        ui.label("Completed SolidCraft exchanges — metadata only. An uncertain outcome is not a successful write.");
        if self.trace.omitted > 0 { ui.label(format!("{} older exchanges omitted", self.trace.omitted)); }
        if self.trace.rows.is_empty() { ui.label("No exchanges recorded."); return; }
        egui::Grid::new("communication_timeline").striped(true).show(ui, |ui| {
            for heading in ["Action", "Request", "Operation", "Outcome", "Duration (ms)"] { ui.strong(heading); }
            ui.end_row();
            for row in &self.trace.rows {
                ui.monospace(row.action_id.to_string());
                ui.monospace(row.request_id.to_string());
                ui.label(row.operation);
                ui.label(row.status.label());
                ui.monospace(format!("{:.3}", row.elapsed.as_secs_f64()*1000.0));
                ui.end_row();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn problems_are_observed_bounded_and_clearable() {
        let mut dock = Dock::default();
        dock.record("Open", "file not found", true);
        assert_eq!(dock.selected, Tab::Problems);
        assert_eq!(dock.problem_count(), 1);
        assert!(dock.problem_text().contains("file not found"));
        dock.record("Run", "source A completed", false);
        assert_eq!(dock.problem_count(), 1);
        assert!(dock.output_text().contains("source A completed"));
        for i in 0..200 { dock.record("Run", &format!("failure {i}"), true); }
        assert_eq!(dock.problem_count(), LIMIT);
        assert!(!dock.problem_text().contains("file not found"));
        dock.clear_local();
        assert_eq!(dock.problem_count(), 0);
        assert!(!dock.output_text().is_empty());
    }
}
