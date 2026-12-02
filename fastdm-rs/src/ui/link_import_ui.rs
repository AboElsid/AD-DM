use eframe::egui;
use tokio::runtime::Handle;
use tokio::sync::oneshot::{self, error::TryRecvError};

use crate::link_import::{read_links, ImportError, ImportSource};
use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::Palette;

#[derive(Default)]
pub struct LinkImport {
    sources: Vec<ImportSource>,
    job: Option<oneshot::Receiver<Result<Vec<String>, ImportError>>>,
    error: Option<ImportError>,
}

impl LinkImport {
    pub fn add(&mut self, sources: Vec<ImportSource>) {
        self.sources.extend(sources);
    }

    pub fn update(&mut self, ctx: &egui::Context, rt: &Handle) -> Option<Vec<String>> {
        if let Some(job) = &mut self.job {
            let result = match job.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Closed) => Err(ImportError::Unreadable),
            };
            self.job = None;
            return match result {
                Ok(links) => Some(links),
                Err(error) => {
                    self.error = Some(error);
                    None
                }
            };
        }
        if self.sources.is_empty() {
            return None;
        }
        self.error = None;
        let sources = std::mem::take(&mut self.sources);
        let (sender, receiver) = oneshot::channel();
        let ctx = ctx.clone();
        rt.spawn_blocking(move || {
            let _ = sender.send(read_links(sources));
            ctx.request_repaint();
        });
        self.job = Some(receiver);
        None
    }

    pub fn status(&mut self, ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
        if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr(lang, "Reading links…", "جارٍ قراءة الروابط…"));
            });
        }
        if let Some(error) = self.error {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    p.danger,
                    match error {
                        ImportError::Unsupported => {
                            tr(lang, "Choose a TXT or CSV file.", "اختر ملفًا نصيًا أو جدولًا مفصولًا بفواصل.")
                        }
                        ImportError::Unreadable => tr(
                            lang,
                            "Could not read the link file.",
                            "تعذّرت قراءة ملف الروابط.",
                        ),
                        ImportError::Large => tr(
                            lang,
                            "Each link file must be 2 MB or smaller.",
                            "يجب ألا يتجاوز حجم كل ملف روابط ٢ ميجابايت.",
                        ),
                        ImportError::InvalidText => tr(
                            lang,
                            "The file could not be decoded as text.",
                            "تعذّر قراءة ترميز الملف النصي.",
                        ),
                        ImportError::Empty => tr(
                            lang,
                            "No HTTP or HTTPS links were found.",
                            "لم يُعثر على روابط ويب صالحة.",
                        ),
                        ImportError::TooMany => tr(
                            lang,
                            "Import up to 100 unique links at a time.",
                            "استورد حتى ١٠٠ رابط فريد في المرة الواحدة.",
                        ),
                    },
                );
                if ui.button(tr(lang, "Dismiss", "إخفاء")).clicked() {
                    self.error = None;
                }
            });
            ui.add_space(6.0);
        }
    }
}
