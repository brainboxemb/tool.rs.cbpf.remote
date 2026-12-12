//! Conversation presentation only: no process, tool dispatch or model authority.
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
use eframe::egui;
use crate::assistant::{Event,Phase,ToolStatus,connection::Snapshot};
use std::time::Duration;
use super::{fences::{self,Section},proposal::Proposals};
use super::super::editor::Editor;

pub(super) fn show(ui:&mut egui::Ui,snapshot:&Snapshot,proposals:&Proposals,editor:&Editor,ready:bool)->Option<(u64,usize)>{
    let mut selected=None;
    let height=ui.available_height().max(0.0);
    egui::ScrollArea::vertical().id_salt("assistant_transcript")
        .max_height(height).min_scrolled_height(0.0).auto_shrink([false,false])
        .stick_to_bottom(true).show(ui,|ui|{
            ui.spacing_mut().item_spacing.y=9.0;
            if snapshot.turns.is_empty(){
                ui.label(egui::RichText::new("Ask about your ForgeScript model. Document tools and isolated Run are not available in this preview.").size(15.0).weak());
            }
            for (index,turn) in snapshot.turns.iter().enumerate(){
                ui.push_id(turn.id,|ui|{
                    let user=&turn.user;
                    let width=(ui.available_width()*0.78).max(100.0);
                    let fill=ui.visuals().selection.bg_fill;
                    let ink=ui.visuals().selection.stroke.color;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min),|ui|{
                        egui::Frame::NONE.fill(fill).corner_radius(egui::CornerRadius::same(9))
                            .inner_margin(egui::Margin::same(10)).show(ui,|ui|{
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min),|ui|{
                                    ui.set_max_width(width);
                                    ui.add(egui::Label::new(egui::RichText::new(user).size(15.0).color(ink)).wrap().selectable(true));
                                    ui.horizontal_wrapped(|ui|{
                                        ui.label(egui::RichText::new(ago(turn.started.elapsed())).size(12.0).color(ink));
                                        if ui.small_button("Copy").clicked(){ui.ctx().copy_text(user.to_owned());}
                                    });
                                });
                            });
                    });
                    let answer=turn.answer_text();
                    if !answer.is_empty(){
                        if let Some(section)=prose(ui,&answer,proposals.can_select(turn,editor,ready)){
                            selected=Some((turn.id,section));
                        }
                        ui.horizontal(|ui|{
                            if ui.small_button("Copy").clicked(){ui.ctx().copy_text(answer.clone());}
                            if let Some(finished)=turn.finished{ui.label(egui::RichText::new(ago(finished.elapsed())).size(12.0).weak());}
                        });
                    }
                    let tools:Vec<_>=turn.events.iter().filter_map(|event|match event{
                        Event::Tool{title,status,..}=>Some((title,status)),_=>None,
                    }).collect();
                    if !tools.is_empty(){
                        let completed=tools.iter().filter(|(_,s)|**s==ToolStatus::Completed).count();
                        let failed=tools.iter().filter(|(_,s)|**s==ToolStatus::Failed).count();
                        egui::CollapsingHeader::new(format!("Agent activity · {completed}/{} reported complete · {failed} failed",tools.len()))
                            .id_salt("activities").default_open(false).show(ui,|ui|{
                                ui.small("Reported by the external agent; not verified Remote actions or CAD measurements.");
                                for (title,status) in tools{
                                    let label=format!("{status:?} · {}",if title.is_empty(){"Tool activity"}else{title});
                                    let text=egui::RichText::new(label).size(13.0);
                                    ui.label(if *status==ToolStatus::Failed{text.color(ui.visuals().error_fg_color)}else{text});
                                }
                            });
                    }
                    if turn.events.contains(&Event::PermissionDenied){
                        ui.label(egui::RichText::new("An agent permission request was cancelled.").size(13.0).color(ui.visuals().warn_fg_color));
                    }
                    if let Some(finished)=turn.finished{
                        ui.label(egui::RichText::new(format!("Finished in {}",duration(finished.saturating_duration_since(turn.started)))).size(12.0).weak());
                    }else if index+1==snapshot.turns.len()&&matches!(snapshot.phase,Phase::Prompting|Phase::Cancelling){
                        ui.horizontal(|ui|{
                            ui.spinner();
                            ui.label(egui::RichText::new(format!("{} for {}",if snapshot.phase==Phase::Cancelling{"Stopping"}else{"Working"},duration(turn.started.elapsed()))).size(13.0).weak());
                        });
                    }
                    ui.add_space(8.0);
                });
            }
        });
    selected
}

fn duration(d:Duration)->String{
    let seconds=d.as_secs();
    if seconds<60{format!("{seconds} s")}else{format!("{} min {} s",seconds/60,seconds%60)}
}
fn ago(d:Duration)->String{
    if d.as_secs()<60{format!("{} s ago",d.as_secs())}else{format!("{} min ago",d.as_secs()/60)}
}

/// Render the same exact fenced sections used for proposal selection.
/// Other Markdown remains readable text, with no executable interpretation.
fn prose(ui:&mut egui::Ui,text:&str,can_review:bool)->Option<usize>{
    let mut selected=None;
    for (index,section) in fences::sections(text).into_iter().enumerate(){
        let python=section.python().is_some();
        ui.push_id(index,|ui|match section{
            Section::Prose(text)=>{
                ui.add(egui::Label::new(egui::RichText::new(text).size(15.0)).wrap().selectable(true));
            }
            Section::Code{text,..}=>{
                egui::Frame::NONE.fill(ui.visuals().faint_bg_color).inner_margin(egui::Margin::same(7)).show(ui,|ui|{
                    ui.add(egui::Label::new(egui::RichText::new(text).monospace().size(14.0)).wrap().selectable(true));
                    if python&&can_review&&!text.trim().is_empty()&&!text.contains('\0')
                        &&ui.small_button("Review source").on_hover_text("Review this complete replacement; do not apply or run it.").clicked(){
                        selected=Some(index);
                    }
                });
            }
        });
    }
    selected
}
