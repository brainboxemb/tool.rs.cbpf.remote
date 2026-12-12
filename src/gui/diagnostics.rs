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
    preferred_height: f32,
    pub(super) trace: TraceSnapshot,
    output: VecDeque<String>,
    problems: VecDeque<String>,
}

impl Default for Dock {
    fn default() -> Self {
        Self { selected: Tab::Output, expanded: true, preferred_height: 180.0, trace: TraceSnapshot::default(),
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
        lines.extend(self.trace.rows.iter().map(|row| format!("{} #{} | {} | {} | {} | {:.3}",
            row.action.label(), row.action_id, row.request_id, row.operation, row.status.label(), row.elapsed.as_secs_f64()*1000.0)));
        lines.join("\n")
    }

    pub(super) fn height(&self,maximum:f32)->f32{
        if self.expanded{self.preferred_height.clamp(155.0,maximum.max(155.0))}else{54.0}
    }

    fn resize_by(&mut self,delta:f32,maximum:f32){
        if self.expanded{self.preferred_height=(self.height(maximum)-delta).clamp(155.0,maximum.max(155.0));}
        else if delta < -3.0{self.expanded=true;}
    }

    // Visible resize grip from the previous Remote's workbench.
    pub(super) fn grip(&mut self,ui:&mut egui::Ui,maximum:f32){
        let (rect,response)=ui.allocate_exact_size(egui::vec2(ui.available_width(),12.0),egui::Sense::click_and_drag());
        let response=response.on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text("Drag to resize; double-click to collapse or expand");
        if response.double_clicked(){self.expanded=!self.expanded;ui.ctx().request_repaint();}
        else if response.dragged(){
            self.resize_by(response.drag_delta().y,maximum);
            ui.ctx().request_repaint();
        }
        let color=if response.hovered()||response.dragged(){ui.visuals().text_color()}else{ui.visuals().weak_text_color()};
        for offset in [-2.0,2.0]{
            ui.painter().line_segment([rect.center()+egui::vec2(-20.0,offset),rect.center()+egui::vec2(20.0,offset)],egui::Stroke::new(1.0,color));
        }
    }

    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Diagnostics");
            for (tab, label) in [(Tab::Problems, format!("Problems ({})", self.problem_count())),
                (Tab::Output, "Output".into()), (Tab::Communication, "Communication".into()), (Tab::Parameters, "Parameters".into()), (Tab::Runs, "Runs".into())] {
                let response = if self.selected == tab {
                    ui.selectable_label(true, label)
                } else {
                    ui.add(egui::Button::new(label).frame_when_inactive(false))
                };
                if response.clicked() { self.select(tab); }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                // The default fonts do not contain the chevron glyphs on all
                // platforms. Draw the same small control with native strokes.
                let label=if self.expanded{"Collapse diagnostics"}else{"Expand diagnostics"};
                let (rect,response)=ui.allocate_exact_size(egui::vec2(24.0,22.0),egui::Sense::click());
                response.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,true,label));
                let response=response.on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.hovered()||response.has_focus(){
                    ui.painter().rect_filled(rect,egui::CornerRadius::same(4),ui.visuals().widgets.hovered.bg_fill);
                }
                let y=if self.expanded{1.0}else{-1.0};
                let center=rect.center();
                ui.painter().add(egui::Shape::line(vec![center+egui::vec2(-4.0,-2.0*y),
                    center+egui::vec2(0.0,2.0*y),center+egui::vec2(4.0,-2.0*y)],
                    egui::Stroke::new(1.4,ui.visuals().text_color())));
                if response.clicked(){self.expanded=!self.expanded;}
            });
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
                ui.label(format!("{} #{}", row.action.label(), row.action_id));
                ui.monospace(row.request_id.to_string());
                ui.label(&row.operation);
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
    fn diagnostic_grip_bounds_height_and_remembers_expanded_size(){
        let mut dock=Dock::default();
        assert_eq!(dock.height(400.0),180.0);
        dock.resize_by(-40.0,400.0);
        assert_eq!(dock.height(400.0),220.0);
        dock.expanded=false;
        assert_eq!(dock.height(400.0),54.0);
        dock.resize_by(-5.0,400.0);
        assert_eq!(dock.height(400.0),220.0);
        dock.resize_by(-1000.0,400.0);
        assert_eq!(dock.height(400.0),400.0);
        dock.resize_by(1000.0,400.0);
        assert_eq!(dock.height(400.0),155.0);
    }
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
