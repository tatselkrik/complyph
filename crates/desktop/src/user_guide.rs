//! Local help for the current workspace. The guide never reads document content.
use crate::{layout, theme::heading, widgets};
use eframe::egui::{self, RichText};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Review,
    Library,
    Updates,
    History,
}

impl Topic {
    fn title(self) -> &'static str {
        match self {
            Self::Review => "Review a document",
            Self::Library => "Find a reference",
            Self::Updates => "Manage sources",
            Self::History => "Saved work",
        }
    }

    fn steps(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Review => &[
                (
                    "Open a PDF or Word document",
                    "In Review, choose a document or drop a PDF or DOCX into the window. To practice, select Word under Try a synthetic sample. For scanned pages, run local OCR and compare the text with each original page.",
                ),
                (
                    "Review a TugmaPH offer",
                    "In TugmaPH, save the offer DOCX in a private folder. Choose Open in ComplyPH if available, or open the saved file here. The DOCX is unencrypted. End session leaves the original file in place. Findings stay separate from hiring decisions.",
                ),
                (
                    "Start with Automatic flags",
                    "Select View passage to see the wording in context. Use Legal basis for the cited provision. A flag is a question for HR. Missing terms, conditions and conflicting figures may need a manual check even if nothing is flagged.",
                ),
                (
                    "Decide only what you can verify",
                    "Open HR review. Confirm an issue only when the rule applies and the evidence supports it. Choose Not applicable for an exclusion or Needs review if facts are missing. Advanced checks shows all 20. For dated checks, use a date in the period you are reviewing and check for amendments and exceptions. In 2027, verify the PhilHealth rate, floor and ceiling manually. The app has no confirmed schedule for that year.",
                ),
                (
                    "Save only when ready",
                    "End session discards unsaved work. Save reading keeps the path and text for comparison. To keep the reading with HR decisions, choose Save review…, verify the original and select Confirm and save. You can skip Save reading.",
                ),
            ],
            Self::Library => &[
                (
                    "Search saved references",
                    "Go to Legal library → Browse. Use Ctrl+F to search by title, instrument or issuer. Try DOLE, then narrow the list by domain. Use Clear filters to restore the full list.",
                ),
                (
                    "Check the source",
                    "Select Read source. Expand Source and verification details for dates, the citation and how the copy was obtained. Identity checks do not establish whether the rule applies today. See Coverage gaps and additional references for missing material.",
                ),
                (
                    "Find the exact wording",
                    "Inside a source, Ctrl+F searches its text. Use Find next to move between matching sections. Section numbers are for reading on screen. Use Save source copy… to check the original pages, tables and figures.",
                ),
                (
                    "Return to the review",
                    "Back to library keeps your search. For a saved finding, open its supporting provision from the report to see the exact version cited at the time.",
                ),
            ],
            Self::Updates => &[
                (
                    "Read offline or check for changes",
                    "Browsing uses saved copies. In Legal library → Updates, find the reference and expand Source updates and downloaded history. Check the public URL before approving daily checks. Approved sources can be contacted while the app is open. Choose Disable checks to stop future requests for that source.",
                ),
                (
                    "Review a download",
                    "Select Update review needed, then Compare and review candidate. Compare wording, dates and scope before adopting or dismissing it. A website layout change can also trigger a download. Affected checks may stay on hold.",
                ),
                (
                    "Add a public reference",
                    "Use Advanced → Add legal source for public PDF or DOCX references only. Enter the citation and leave unknown dates blank. An import alone enables neither network checks nor new rules. Keep employment documents in Review.",
                ),
                (
                    "Maintain the library",
                    "Advanced → Maintain library opens source details, version comparison, rule revalidation and history. Use Updates → Discover official issuances to inspect publication listings. A listing may omit relevant changes.",
                ),
            ],
            Self::History => &[
                (
                    "Know what stays on this PC",
                    "One-time review keeps the current reading in memory until you end it, switch files or exit. Switching pages leaves it open. Next file discards unsaved work and opens the next selection. An enabled watched folder still records file entries automatically.",
                ),
                (
                    "Manage saved history",
                    "In Settings → Manage storage, select records to remove or choose Clear all history. Check the names before confirming. This removes saved readings, reviews and notes. Originals, exports, existing backups and watched-folder records remain separate.",
                ),
                (
                    "Choose how long to keep work",
                    "Automatic cleanup starts off. Choose 7, 30 or 90 days, then Review schedule and Enable cleanup. At startup, ComplyPH checks the time since the last saved activity. Viewing a report does not extend it. Choose Keep until removed and Turn off cleanup to stop. Importing a workspace resets cleanup to off.",
                ),
                (
                    "Back up saved work on Windows",
                    "In Settings, choose Create encrypted backup. Keep the whole folder under backups, including workspace.key. Use the same Windows profile on this PC. In an empty workspace, choose Import an existing workspace and select the backup folder. Back up original files and exports separately.",
                ),
                (
                    "Compare versions",
                    "Open a saved entry and choose Version history / compare… from Document actions. Add revised document saves that revision. At the same path, save the changed reading to keep a new version. Select two readings to compare.",
                ),
                (
                    "Reopen a saved review",
                    "In Reports, select Open connected review. Check the version before acting on it. Review current file starts a fresh assessment. Earlier reviews keep their original findings.",
                ),
                (
                    "Record follow-up",
                    "Use Reviewer notes and status to explain your decision. Save reviewer update before exporting. A follow-up status records your assessment and does not change the original document.",
                ),
                (
                    "Share deliberately",
                    "Export PDF… creates a separate file. Copy full report JSON places report data on the clipboard. Check the contents and destination for confidential information before sharing. AI review is a future preview.",
                ),
            ],
        }
    }
}

#[derive(Default)]
pub struct Guide {
    topic: Option<Topic>,
}

impl Guide {
    pub fn open(&mut self, topic: Topic) {
        self.topic = Some(topic);
    }

    pub fn is_open(&self) -> bool {
        self.topic.is_some()
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let Some(mut topic) = self.topic else { return };
        let mut open = true;
        layout::window(
            ctx,
            egui::Window::new("User guide")
                .id(egui::Id::unique("user-guide"))
                .open(&mut open)
                .default_size([620., 550.])
                .default_pos(ctx.content_rect().right_top() + egui::vec2(-652., 32.))
                .collapsible(false),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for item in [
                    Topic::Review,
                    Topic::Library,
                    Topic::Updates,
                    Topic::History,
                ] {
                    ui.selectable_value(&mut topic, item, item.title());
                }
            });
            ui.add_space(12.);
            for (index, (title, body)) in topic.steps().iter().enumerate() {
                ui.label(RichText::new(format!("{}. {title}", index + 1)).font(heading(17.)));
                ui.label(*body);
                ui.add_space(12.);
            }
            widgets::muted(
                ui,
                "F1 opens help for the current page. This guide works offline.",
            );
        });
        self.topic = open.then_some(topic);
    }
}
