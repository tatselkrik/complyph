//! Local, synthetic safeguards. No document or connection is loaded.
use crate::{theme::*, widgets};
use complyph_ai::validation::{self, Report};
use eframe::egui::{self, RichText};
#[derive(Default)]
pub struct AiSafety {
    report: Option<Report>,
}
impl AiSafety {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("AI review safeguards").font(heading(19.0)));
            widgets::muted(ui, "Run fictional examples through local redaction, preview, citation and response safeguards. This check does not contact OpenAI, load your connection or inspect your documents.");
            if widgets::secondary(ui, "Run local AI checks").clicked() {
                self.report = Some(validation::run());
            }
            if let Some(report) = &self.report {
                let passed = report.checks.iter().filter(|c| c.passed).count();
                ui.colored_label(
                    if report.passed() { palette(ui).green } else { palette(ui).red },
                    format!("{passed} / {} local safeguards passed", report.checks.len()),
                );
                widgets::muted(ui, "Passing these checks does not establish ChatGPT plan access, legal accuracy or complete redaction. Live account testing and qualified legal review remain separate.");
                if ui.button("Copy safeguard report").clicked() {
                    match serde_json::to_string_pretty(report) {
                        Ok(text) => ui.ctx().copy_text(text),
                        Err(_) => {
                            ui.colored_label(palette(ui).red, "The safeguard report could not be copied.");
                        }
                    }
                }
                ui.collapsing("Safeguard details", |ui| {
                    for check in &report.checks {
                        ui.label(format!("{} · {}", if check.passed { "Passed" } else { "Failed" }, check.id));
                    }
                });
            }
            ui.collapsing("Test AI review with a fictional document", |ui| {
                ui.label("Open a document from the packaged Samples folder. The Synthetic AI review baseline, issues and ambiguous files contain fictional identifiers and independently stated review expectations.");
                ui.label("Run an offline check first to make its preserved legal excerpts available. Open AI review, continue with ChatGPT, choose passages and complete supporting excerpts, then inspect all outgoing fields before approving Send to OpenAI.");
                ui.label("For the issues sample, inspect the stated 9-hour day, 20% overtime premium and 3-day service incentive leave entitlement. For the ambiguous sample, missing figures and unconfirmed coverage should produce questions, not a full compliance verdict.");
                widgets::muted(ui, "The AI-validation.md guide and expected-ai-review.json file explain the cases and the remaining live-account checks. No command prompt is required for normal use.");
            });
        });
    }
}
pub fn run_cli(args: Vec<std::ffi::OsString>) -> Result<(), String> {
    if args.len() != 2 || args[0] != "--output" {
        return Err(
            "Use --ai-safety-check --output NEW-JSON. No workspace or document is accepted.".into(),
        );
    }
    let path = std::path::Path::new(&args[1]);
    let report = validation::run();
    let bytes = serde_json::to_vec_pretty(&report)
        .map_err(|_| "The synthetic safeguard report could not be encoded.")?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| "Choose a new safeguard report file; existing files are never overwritten.")?;
    use std::io::Write;
    if file
        .write_all(&bytes)
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("The safeguard report could not be saved.".into());
    }
    if !report.passed() {
        return Err("A local AI safeguard failed. See the fictional-case report; no OpenAI request was made.".into());
    }
    Ok(())
}
