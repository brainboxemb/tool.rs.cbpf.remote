//! Editor rendering. Tab state is independent of egui.

pub(super) use crate::document::{Editor, RunSource};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabAction { Select(u64), Close(u64) }

impl Editor {
    pub(super) fn widget_id(&self) -> egui::Id { egui::Id::new(("source-editor", self.active_id())) }

    pub(super) fn history_available(&self,ctx:&egui::Context,redo:bool)->bool {
        let Some(state)=egui::TextEdit::load_state(ctx,self.widget_id()) else{return false;};
        let Some(cursor)=state.cursor.char_range() else{return false;};
        let current=(cursor,self.text().to_owned());
        let undo=state.undoer();
        if redo{undo.has_redo(&current)}else{undo.has_undo(&current)}
    }

    pub(super) fn history_action(&mut self,ctx:&egui::Context,redo:bool) {
        let id=self.widget_id();
        let Some(mut state)=egui::TextEdit::load_state(ctx,id) else{return;};
        let Some(cursor)=state.cursor.char_range() else{return;};
        let current=(cursor,self.text().to_owned());
        let mut undo=state.undoer();
        let next=(if redo{undo.redo(&current)}else{undo.undo(&current)}).cloned();
        if let Some((selection,text))=next{
            self.set_text(text);
            state.cursor.set_char_range(Some(selection));
            state.set_undoer(undo);
            state.store(ctx,id);
            ctx.memory_mut(|m|m.request_focus(id));
            ctx.request_repaint();
        }
    }

    /// One exact-source replacement, using the existing editor undoer.
    pub(super) fn replace_captured_source(&mut self, ctx: &egui::Context, capture: &RunSource,
                                         replacement: String) -> Result<(), String> {
        if !self.matches_run(capture) { return Err("The active source changed before approval.".into()); }
        crate::model_run::validate_source(&replacement)?;
        let id = self.widget_id();
        let original = self.text().to_owned();
        if original == replacement { return self.accept_agent_source(capture, replacement); }
        replace_with_history(ctx,id,original,replacement,true,|text|self.accept_agent_source(capture,text))?;
        ctx.memory_mut(|m| m.request_focus(id));
        Ok(())
    }

    /// The Assistant owner must preserve the same undo path for inactive models.
    #[cfg(test)]
    pub(crate) fn update_agent_model_with_history(&mut self,ctx:&egui::Context,id:u64,revision:u64,source:&str)->Result<(),String>{
        let tab=self.tabs().iter().find(|tab|tab.id()==id).ok_or("Unknown model")?;
        if tab.revision()!=revision||revision==u64::MAX{return Err("Stale model revision".into());}
        crate::model_run::validate_source(source)?;
        let original=tab.text().to_owned();
        if original==source{return self.update_agent_model(id,revision,source);}
        replace_with_history(ctx,egui::Id::new(("source-editor",id)),original,source.to_owned(),false,
            |text|self.update_agent_model(id,revision,&text))
    }

    pub(super) fn draw_source(&mut self, ui: &mut egui::Ui) -> Option<TabAction> {
        let selected = self.active_id();
        let mut requested = None;
        let mut close_requested = None;
        egui::ScrollArea::horizontal().id_salt("source-tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x=1.0;
                for tab in self.tabs() {
                    let active=tab.id()==selected;
                    let title=format!("{}{}",tab.label(),if tab.dirty(){" *"}else{""});
                    ui.push_id(tab.id(),|ui|{
                        let fill=if active{ui.visuals().text_edit_bg_color()}else{ui.visuals().panel_fill};
                        let frame=egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(3,1)).show(ui,|ui|{
                            ui.horizontal(|ui|{
                                ui.spacing_mut().item_spacing.x=0.0;
                                if ui.add(egui::Button::new(title).frame_when_inactive(false))
                                    .on_hover_text(tab.path()).clicked(){requested=Some(tab.id());}
                                if ui.add(egui::Button::new("×").frame_when_inactive(false).min_size(egui::vec2(20.0,20.0)))
                                    .on_hover_text("Close tab").clicked(){close_requested=Some(tab.id());}
                            });
                        });
                        let rect=frame.response.rect;
                        if active{
                            ui.painter().line_segment([rect.left_bottom(),rect.right_bottom()],
                                egui::Stroke::new(2.0,ui.visuals().hyperlink_color));
                        }else{
                            ui.painter().line_segment([rect.right_top(),rect.right_bottom()],
                                ui.visuals().widgets.noninteractive.bg_stroke);
                        }
                    });
                }
            });
        });
        // The View owns project association and dirty-switch decisions.
        ui.separator();
        if !self.path().is_empty() {
            let path=std::path::Path::new(self.path());
            let file=path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            let parent=path.parent().and_then(|p|p.file_name()).map(|p|p.to_string_lossy());
            let label=parent.map_or_else(||file.to_string(),|parent|format!("{parent}  /  {file}"));
            ui.add(egui::Label::new(egui::RichText::new(label).weak()).truncate()).on_hover_text(self.path());
        }
        if !self.notice.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.notice);
        }
        let widget = self.widget_id();
        let tab = self.active_tab_mut();
        ui.push_id(("source-tab", tab.id()), |ui| {
            egui::ScrollArea::both().id_salt("model-source-scroll").show(ui, |ui| {
                let height = ui.available_height().max(240.0);
                let width = ui.available_width().max(200.0);
                // Use the editor's actual layout rather than estimating row height.
                // This keeps blank lines, Unicode and wrapped rows aligned.
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let digits = (tab.text().bytes().filter(|&b| b == b'\n').count() + 1)
                    .to_string().len().max(3);
                let gutter_width = ui.painter().layout_no_wrap(
                    "0".repeat(digits), font.clone(), ui.visuals().text_color()).size().x + 12.0;
                ui.horizontal_top(|ui| {
                    let (_, gutter) = ui.allocate_space(egui::vec2(gutter_width, 0.0));
                    let edit_width = (width - gutter_width - ui.spacing().item_spacing.x).max(100.0);
                    let output = tab.edit_text(|text| {
                        let output = egui::TextEdit::multiline(text)
                            .id(widget).code_editor().desired_width(f32::INFINITY).desired_rows(20)
                            .min_size(egui::vec2(edit_width, height)).show(ui);
                        let changed = output.response.changed();
                        (output, changed)
                    });
                    let gutter = egui::Rect::from_min_max(
                        egui::pos2(gutter.left(), output.response.rect.top()),
                        egui::pos2(gutter.right(), output.response.rect.bottom()));
                    let clip = ui.clip_rect().intersect(gutter);
                    let painter = ui.painter().with_clip_rect(clip);
                    for (row, number) in output.galley.rows.iter().zip(
                        logical_line_numbers(output.galley.rows.iter().map(|row| row.ends_with_newline))) {
                        let y = output.galley_pos.y + row.rect().center().y;
                        if let Some(number) = number.filter(|_| y >= clip.top() - font.size && y <= clip.bottom() + font.size) {
                            painter.text(egui::pos2(gutter.right() - 6.0, y),
                                egui::Align2::RIGHT_CENTER, number.to_string(),
                                font.clone(), ui.visuals().weak_text_color());
                        }
                    }
                });
            });
        });
        close_requested.map(TabAction::Close).or_else(|| requested.map(TabAction::Select))
    }
}


/// Each visual row receives the logical source number only at paragraph start.
fn logical_line_numbers(rows: impl Iterator<Item = bool>) -> impl Iterator<Item = Option<usize>> {
    let mut line = 1;
    let mut start = true;
    rows.map(move |ends_with_newline| {
        let number = start.then_some(line);
        if ends_with_newline { line += 1; }
        start = ends_with_newline;
        number
    })
}


fn replace_with_history(ctx:&egui::Context,id:egui::Id,original:String,replacement:String,
    require_state:bool,commit:impl FnOnce(String)->Result<(),String>)->Result<(),String>{
    use egui::text::{CCursor, CCursorRange};
    let mut state=match egui::TextEdit::load_state(ctx,id){
        Some(state)=>state,
        None if require_state=>return Err("The source editor state is unavailable; reopen the review.".into()),
        None=>Default::default(),
    };
        let old_count = original.chars().count();
        let new_count = replacement.chars().count();
        let previous = state.cursor.char_range()
            .unwrap_or_else(|| CCursorRange::one(CCursor::new(old_count)));
        let old_selection = CCursorRange::two(
            CCursor::new(usize::from(previous.secondary.index).min(old_count)),
            CCursor::new(usize::from(previous.primary.index).min(old_count)));
        let new_selection = CCursorRange::two(
            CCursor::new(usize::from(previous.secondary.index).min(new_count)),
            CCursor::new(usize::from(previous.primary.index).min(new_count)));
        // Adapted from the previous Remote source_ui.rs (MIT).
        let mut undo = state.undoer();
        undo.add_undo(&(old_selection, original));
        let next=(new_selection,replacement.clone());
        // A newly accepted edit replaces the old redo branch, just like typing.
        // add_undo alone does not clear egui's redo entries.
        undo.feed_state(ctx.input(|i|i.time),&next);
        undo.add_undo(&next);
        state.set_undoer(undo);
        state.cursor.set_char_range(Some(new_selection));

    commit(replacement)?;
    state.store(ctx,id);
    ctx.request_repaint();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_agent_update_undo_preserves_tab_and_file(){
        let ctx=egui::Context::default();
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().join("original.py");
        std::fs::write(&path,"model = 1").unwrap();
        let mut editor=Editor::default();
        editor.open_path(path.to_str().unwrap()).unwrap();
        let id=editor.active_id();
        let revision=editor.tabs().iter().find(|t|t.id()==id).unwrap().revision();
        editor.new_buffer().unwrap();
        let other=editor.active_id();
        editor.set_text("unrelated".into());
        assert!(editor.update_agent_model_with_history(&ctx,id,revision,"model = 2").is_ok());
        assert!(editor.update_agent_model_with_history(&ctx,id,revision,"model = 3").is_err());
        assert_eq!(editor.active_id(),other);
        assert_eq!(editor.text(),"unrelated");
        editor.select(id).unwrap();
        assert_eq!(editor.text(),"model = 2");
        assert!(editor.capture_source().is_agent_origin());
        assert!(editor.history_available(&ctx,false));
        editor.history_action(&ctx,false);
        assert_eq!(editor.text(),"model = 1");
        assert!(editor.capture_source().is_agent_origin());
        assert!(editor.history_available(&ctx,true));
        editor.history_action(&ctx,true);
        assert_eq!(editor.text(),"model = 2");
        assert_eq!(std::fs::read_to_string(path).unwrap(),"model = 1");
        assert!(editor.contains_dirty_source("unrelated"));
    }

    #[test]
    fn exact_replacement_uses_existing_editor_undo_and_preserves_saved_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("model.py");
        std::fs::write(&path, "# saved\n").unwrap();
        let mut editor = Editor::default();
        editor.set_text("other dirty source".into());
        editor.open_path(path.to_str().unwrap()).unwrap();
        let id = editor.active_id();
        let original = "# Unsaved café 🧰\nmodel = Box(";
        let replacement = "from cbpf import Box\nmodel = Box(1, 2, 3)\n";
        editor.set_text(original.into());
        let capture = editor.capture_source();
        let ctx = egui::Context::default();
        let draw = |editor: &mut Editor, input: egui::RawInput| {
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_max_width(500.0); ui.set_max_height(300.0);
                editor.draw_source(ui);
            });
            output.textures_delta.clear(); // Headless input test; no renderer.
        };
        draw(&mut editor, egui::RawInput::default());
        editor.replace_captured_source(&ctx, &capture, replacement.into()).unwrap();
        assert!(editor.capture_source().is_agent_origin());
        assert_eq!(editor.text(), replacement);
        assert!(editor.dirty());
        assert_eq!(editor.active_id(), id);
        assert_eq!(editor.path(), path.to_str().unwrap());
        assert!(editor.contains_dirty_source("other dirty source"));
        assert!(editor.replace_captured_source(&ctx, &capture, "stale".into()).is_err());
        assert_eq!(editor.text(), replacement);

        let key = |modifiers: egui::Modifiers| egui::RawInput {
            events: vec![egui::Event::Key { key: egui::Key::Z, physical_key: Some(egui::Key::Z),
                pressed: true, repeat: false, modifiers }],
            ..Default::default()
        };
        draw(&mut editor, egui::RawInput::default());
        assert!(editor.history_available(&ctx,false));
        editor.history_action(&ctx,false);
        assert_eq!(editor.text(), original);
        assert!(editor.history_available(&ctx,true));
        assert!(!editor.matches_run(&capture), "Undo must not revive the original capture");
        let undone = editor.capture_source();
        assert!(undone.is_agent_origin(), "Undo must not promote source origin");
        assert!(editor.dirty());
        draw(&mut editor, egui::RawInput::default());
        draw(&mut editor, key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT));
        assert_eq!(editor.text(), replacement);
        assert!(!editor.matches_run(&undone), "Redo must advance the revision");
        assert!(editor.capture_source().is_agent_origin());
        assert!(editor.dirty());
        assert_eq!(std::fs::read(&path).unwrap(), b"# saved\n");
        assert!(editor.contains_dirty_source("other dirty source"));
    }

    #[test]
    fn new_replacement_after_undo_discards_redo_without_touching_other_tab(){
        let ctx=egui::Context::default();
        let mut editor=Editor::default();
        editor.set_text("# background".into());
        let background=editor.active_id();
        editor.new_buffer().unwrap();
        editor.set_text("# original café".into());
        let active=editor.active_id();
        let mut output=ctx.run_ui(egui::RawInput::default(),|ui|{editor.draw_source(ui);});
        output.textures_delta.clear(); // Headless input test; no renderer.
        let initial=editor.capture_source();
        editor.replace_captured_source(&ctx,&initial,"# first".into()).unwrap();
        editor.history_action(&ctx,false);
        assert_eq!(editor.text(),"# original café");
        assert!(editor.history_available(&ctx,true));
        let new_capture=editor.capture_source();
        editor.replace_captured_source(&ctx,&new_capture,"# second".into()).unwrap();
        assert!(!editor.history_available(&ctx,true));
        editor.history_action(&ctx,true);
        assert_eq!(editor.text(),"# second");
        editor.history_action(&ctx,false);
        assert_eq!(editor.text(),"# original café");
        assert!(!editor.matches_run(&new_capture));
        editor.history_action(&ctx,true);
        assert_eq!(editor.text(),"# second");
        editor.select(background).unwrap();
        assert_eq!(editor.text(),"# background");
        assert!(!editor.history_available(&ctx,false));
        editor.select(active).unwrap();
        assert_eq!(editor.text(),"# second");
    }

    #[test]
    fn rendered_close_control_targets_inactive_tab_in_both_themes() {
        fn close_positions(shape: &egui::Shape, positions: &mut Vec<egui::Pos2>) {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == "×" => {
                    positions.push(text.pos + text.galley.size() / 2.0);
                }
                egui::Shape::Vec(shapes) => for shape in shapes { close_positions(shape, positions); },
                _ => {}
            }
        }
        for dark in [false, true] {
            let ctx = egui::Context::default();
            crate::gui::theme::apply(&ctx, dark);
            let mut editor = Editor::default();
            let first = editor.active_id();
            editor.new_buffer().unwrap();
            let active = editor.active_id();
            let mut requested = None;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_max_width(360.0);
                ui.set_max_height(300.0);
                requested = editor.draw_source(ui);
            });
            output.textures_delta.clear(); // Headless input test; no renderer.
            assert!(requested.is_none());
            let mut positions = Vec::new();
            for shape in &output.shapes { close_positions(&shape.shape, &mut positions); }
            assert_eq!(positions.len(), 2, "each source tab must render a close button");
            positions.sort_by(|a, b| a.x.total_cmp(&b.x));
            let pos = positions[0];
            for pressed in [true, false] {
                let input = egui::RawInput {
                    events: vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                        pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    ui.set_max_width(360.0);
                    ui.set_max_height(300.0);
                    requested = editor.draw_source(ui);
                });
                output.textures_delta.clear();
            }
            assert_eq!(requested, Some(TabAction::Close(first)));
            assert_eq!(editor.active_id(), active);
            editor.close_tab(first, false).unwrap();
            assert_eq!(editor.tab_count(), 1);
            assert_eq!(editor.active_id(), active);
        }
    }

    #[test]
    fn rendered_tab_click_reports_selection_to_view_without_changing_buffer() {
        fn find(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == label =>
                    Some(text.pos + text.galley.size() / 2.0),
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, label)),
                _ => None,
            }
        }
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("first.py");
        std::fs::write(&file, "# first").unwrap();
        let mut editor = Editor::default();
        editor.open_path(file.to_str().unwrap()).unwrap();
        let first = editor.active_id();
        editor.set_text("# unsaved first".into());
        editor.new_buffer().unwrap();
        let active = editor.active_id();
        editor.set_text("# unsaved second".into());
        let mut action = None;
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(360.0); ui.set_max_height(300.0);
            action = editor.draw_source(ui);
        });
        frame.textures_delta.clear();
        let pos = frame.shapes.iter().find_map(|s| find(&s.shape, "first.py *")).unwrap();
        assert!(action.is_none());
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_max_width(360.0); ui.set_max_height(300.0);
                action = editor.draw_source(ui);
            });
            output.textures_delta.clear();
        }
        assert_eq!(action, Some(TabAction::Select(first)));
        assert_eq!(editor.active_id(), active);
        assert_eq!(editor.text(), "# unsaved second");
        assert!(editor.contains_dirty_source("# unsaved first"));
    }

    #[test]
    fn rendered_gutter_matches_source_rows_in_both_themes() {
        fn collect(shape: &egui::Shape, texts: &mut Vec<(String, Vec<f32>)>) {
            match shape {
                egui::Shape::Text(text) => texts.push((text.galley.text().to_owned(),
                    text.galley.rows.iter().map(|row| text.pos.y + row.rect().center().y).collect())),
                egui::Shape::Vec(shapes) => for shape in shapes { collect(shape, texts); },
                _ => {}
            }
        }
        let source = "alpha\n\nbeta\n";
        for dark in [true, false] {
            let ctx = egui::Context::default();
            crate::gui::theme::apply(&ctx, dark);
            let mut editor = Editor::default();
            editor.set_text(source.into());
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_max_width(360.0);
                ui.set_max_height(300.0);
                let _ = editor.draw_source(ui);
            });
            // No renderer is attached to this layout test.
            output.textures_delta.clear();
            let mut texts = Vec::new();
            for shape in &output.shapes { collect(&shape.shape, &mut texts); }
            let (_, rows) = texts.iter().find(|(text, _)| text == source)
                .expect("actual source text was not drawn");
            assert_eq!(rows.len(), 4);
            for (index, row) in rows.iter().enumerate() {
                let (_, position) = texts.iter().find(|(text, _)| *text == (index + 1).to_string())
                    .expect("logical line number was not drawn");
                assert!((position[0] - row).abs() <= 1.0, "line {}: {:?} vs {}", index + 1, position, row);
            }
            assert_eq!(editor.text(), source);
            assert!(editor.dirty());
        }
    }

    #[test]
    fn line_numbers_follow_logical_lines_not_wrapped_rows() {
        let numbers = |rows: &[bool]| logical_line_numbers(rows.iter().copied()).collect::<Vec<_>>();
        assert_eq!(numbers(&[false]), vec![Some(1)]); // empty source
        assert_eq!(numbers(&[true, true, false]), vec![Some(1), Some(2), Some(3)]);
        assert_eq!(numbers(&[false, false, true, false, true, false]),
            vec![Some(1), None, None, Some(2), None, Some(3)]);
    }
}
