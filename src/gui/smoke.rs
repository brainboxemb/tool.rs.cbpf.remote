//! Automated checks exercise the same View actions as ordinary users.

use super::view::View;
use crate::connection::{Client, Command, Config, State};
use crate::model_run::{ModelInput, ModelSource};
use eframe::egui;
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub enum Mode {
    Normal,
    ConnectionSmoke,
    PortableModelSmoke,
    ModelSmoke { config: Config, input: ModelInput },
}

#[derive(Clone, Copy)]
enum Kind { Connection, Model }

pub(super) struct Smoke {
    kind: Kind,
    phase: u8,
    started: Option<Instant>,
    completed: Rc<Cell<bool>>,
}

impl Smoke {
    pub(super) fn prepare(
        mode: Mode, view: &mut View, completed: Rc<Cell<bool>>,
    ) -> Result<Option<Self>, String> {
        let kind = match mode {
            Mode::Normal => return Ok(None),
            Mode::ConnectionSmoke => {
                view.manual_connection = true;
                view.port = "1".into();
                view.token_file = std::env::temp_dir().to_string_lossy().into_owned();
                Kind::Connection
            }
            Mode::ModelSmoke { config, input } => {
                view.manual_connection = true;
                view.port = config.port.to_string();
                view.token_file = config.token_file.to_string_lossy().into_owned();
                view.editor.python = input.python.to_string_lossy().into_owned();
                view.editor.cbpf_source = input.cbpf_source.to_string_lossy().into_owned();
                let ModelSource::File(path) = input.source else {
                    return Err("Model smoke requires the reference file".into());
                };
                prepare_model(view, &path)?;
                Kind::Model
            }
            Mode::PortableModelSmoke => {
                let root = super::portable::root()?;
                if super::portable::runtime_at(&root).is_none() {
                    return Err("Missing included runtime".into());
                }
                prepare_model(view, &root.join("examples/absolute_box.py"))?;
                Kind::Model
            }
        };
        Ok(Some(Self { kind, phase: 0, started: None, completed }))
    }

    pub(super) fn advance(&mut self, view: &mut View, client: &mut Client, ctx: &egui::Context) {
        // A viewport close is asynchronous; do not emit another result next frame.
        if self.completed.get() { return; }
        let elapsed = self.started.get_or_insert_with(Instant::now).elapsed();
        let limit = match self.kind { Kind::Connection => 5, Kind::Model => 45 };
        if elapsed >= Duration::from_secs(limit) {
            eprintln!("GUI smoke deadline: {}", view.message);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        match self.kind {
            Kind::Connection => {
                match self.phase {
                    0 => { view.connect(client); self.phase = 1; }
                    1 if client.state() == State::Failed && !view.message.is_empty() => {
                        view.submit(client, Command::Disconnect);
                        self.phase = 2;
                    }
                    2 if client.state() == State::Disconnected => self.phase = 3,
                    _ => {}
                }
                if self.phase == 3 && elapsed >= Duration::from_millis(250) {
                    println!("GUI smoke passed");
                    self.completed.set(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Kind::Model => {
                if self.phase > 0 && (client.state() == State::Failed ||
                    (client.state() == State::Disconnected && !view.message.is_empty())) {
                    eprintln!("GUI model smoke failed: {}", view.message);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                match self.phase {
                    0 => { view.connect(client); self.phase = 1; }
                    1 if client.state() == State::Connected => {
                        view.run_model(client);
                        self.phase = 2;
                    }
                    2 if client.state() == State::Connected && view.model_result.is_some()
                        && elapsed >= Duration::from_millis(250) => {
                        let result = view.model_result.as_ref().unwrap();
                        if !view.editor.dirty() {
                            eprintln!("GUI model smoke lost unsaved source");
                        } else {
                            println!("{}", json!({
                                "document_id": result.document_id,
                                "design": result.execution.value,
                                "measurement": result.measurement,
                                "native_calls": result.native_calls,
                                "native_ms": result.native_duration.as_secs_f64() * 1000.0,
                                "total_ms": result.elapsed.as_secs_f64() * 1000.0,
                                "unsaved_source": true
                            }));
                            self.completed.set(true);
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    _ => {}
                }
            }
        }
    }
}

fn prepare_model(view: &mut View, path: &std::path::Path) -> Result<(), String> {
    view.editor.open_path(&path.to_string_lossy())?;
    let edited = view.editor.text.replacen("Box(60,", "Box(45,", 1);
    if edited == view.editor.text { return Err("Unexpected model smoke fixture".into()); }
    view.editor.text = edited;
    Ok(())
}
