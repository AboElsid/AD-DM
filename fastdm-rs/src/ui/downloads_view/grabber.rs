use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{self, RichText, Vec2};
use tokio::runtime::Handle;
use tokio::sync::oneshot::{self, error::TryRecvError};

use crate::config::format_bytes;
use crate::manager::DownloadManager;
use crate::models::AppLanguage;
use crate::site_grabber::{self, ScanError, ScanResult};
use crate::ui::arabic::tr;
use crate::ui::theme::{ghost_button, Palette};

/// Extension filter, pattern, minimum KiB, maximum KiB.
type FilterKey = (String, String, u64, u64);

struct ScanJob {
    task: tokio::task::JoinHandle<()>,
    result: oneshot::Receiver<Result<ScanResult, ScanError>>,
}

#[derive(Default)]
pub struct SiteGrabber {
    open: bool,
    url: String,
    extension_filter: String,
    min_kib: u64,
    max_kib: u64,
    pattern: String,
    selected: HashSet<usize>,
    result: Option<ScanResult>,
    error: Option<ScanError>,
    job: Option<ScanJob>,
    /// Filters the cached `filtered` list was computed for; `None` forces a recompute.
    filter_key: Option<FilterKey>,
    filtered: Vec<usize>,
    pattern_invalid: bool,
}

impl SiteGrabber {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        lang: AppLanguage,
        manager: &Arc<DownloadManager>,
        rt: &Handle,
    ) -> bool {
        if !self.open {
            return false;
        }
        if let Some(job) = &mut self.job {
            match job.result.try_recv() {
                Ok(Ok(result)) => {
                    self.result = Some(result);
                    self.filter_key = None;
                    self.job = None;
                }
                Ok(Err(error)) => {
                    self.error = Some(error);
                    self.job = None;
                }
                Err(TryRecvError::Closed) => {
                    self.error = Some(ScanError::Fetch);
                    self.job = None;
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120))
                }
            }
        }

        let mut open = true;
        let mut added = false;
        let width = (ctx.screen_rect().width() - 64.0).clamp(280.0, 550.0);
        egui::Window::new(tr(lang, "Site grabber", "التقاط روابط الموقع"))
            .id(egui::Id::new("site_grabber"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(p.card)
                    .rounding(8.0)
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.label(tr(lang, "Page URL", "رابط الصفحة"));
                super::super::reading_row(ui, lang, 32.0, false, |ui| {
                    let input = ui.add(
                        egui::TextEdit::singleline(&mut self.url)
                            .desired_width((width - 124.0).max(100.0)),
                    );
                    if self.job.is_some() {
                        if ghost_button(
                            ui,
                            p,
                            &tr(lang, "Cancel scan", "إلغاء الفحص"),
                            Vec2::new(104.0, 30.0),
                            true,
                        )
                        .clicked()
                        {
                            self.cancel();
                        }
                    } else {
                        let ready = !self.url.trim().is_empty();
                        let clicked = ghost_button(
                            ui,
                            p,
                            &tr(lang, "Find files", "البحث عن الملفات"),
                            Vec2::new(104.0, 30.0),
                            ready,
                        )
                        .clicked();
                        let enter = input.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        if ready && (clicked || enter) {
                            self.start(manager, rt);
                        }
                    }
                });
                if self.job.is_some() {
                    super::super::reading_row(ui, lang, 24.0, false, |ui| {
                        ui.spinner();
                        ui.label(tr(
                            lang,
                            "Checking links on this page…",
                            "جارٍ فحص الروابط في هذه الصفحة…",
                        ));
                    });
                }
                if let Some(error) = self.error {
                    ui.colored_label(p.danger, error_text(lang, error));
                }
                if self.result.is_some() {
                    added = self.show_results(ui, p, lang, manager, rt, width);
                }
            });
        if !open {
            self.cancel();
        }
        self.open = open && !added;
        added
    }

    fn start(&mut self, manager: &DownloadManager, rt: &Handle) {
        let url = self.url.clone();
        let settings = manager.get_settings();
        let (sender, result) = oneshot::channel();
        let task = rt.spawn(async move {
            let _ = sender.send(site_grabber::scan(&url, &settings).await);
        });
        self.job = Some(ScanJob { task, result });
        self.error = None;
        self.result = None;
        self.filter_key = None;
        self.filtered.clear();
        self.selected.clear();
    }

    fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.task.abort();
        }
    }

    /// Rebuilds the visible file list. The regex is compiled here, once per filter
    /// change, instead of on every frame.
    fn recompute_filter(&mut self) {
        let Some(result) = &self.result else {
            self.filtered.clear();
            return;
        };
        let extensions = self
            .extension_filter
            .split(|ch: char| ch.is_whitespace() || ch == ',')
            .map(|ext| ext.trim_start_matches('.').to_ascii_lowercase())
            .filter(|ext| !ext.is_empty())
            .collect::<HashSet<_>>();
        let pattern_text = self.pattern.trim();
        let pattern = if pattern_text.is_empty() {
            None
        } else {
            match regex::Regex::new(pattern_text) {
                Ok(pattern) => Some(pattern),
                Err(_) => {
                    self.pattern_invalid = true;
                    self.filtered.clear();
                    return;
                }
            }
        };
        self.pattern_invalid = false;
        self.filtered = result
            .files
            .iter()
            .enumerate()
            .filter_map(|(index, file)| {
                site_grabber::matches_filter(
                    file,
                    &extensions,
                    self.min_kib.saturating_mul(1024),
                    self.max_kib.saturating_mul(1024),
                    pattern.as_ref(),
                )
                .then_some(index)
            })
            .collect();
    }

    fn show_results(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        lang: AppLanguage,
        manager: &Arc<DownloadManager>,
        rt: &Handle,
        width: f32,
    ) -> bool {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.extension_filter)
                    .desired_width(143.0)
                    .hint_text(tr(
                        lang,
                        "Extensions, e.g. pdf, zip",
                        "الامتدادات، مثل: pdf, zip",
                    )),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.pattern)
                    .desired_width(184.0)
                    .char_limit(512)
                    .hint_text(tr(lang, "Regular expression", "تعبير نمطي")),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr(lang, "Minimum KB", "الحد الأدنى بالكيلوبايت"));
            ui.add(egui::DragValue::new(&mut self.min_kib).range(0..=u32::MAX as u64));
            ui.label(tr(lang, "Maximum KB", "الحد الأقصى بالكيلوبايت"));
            ui.add(egui::DragValue::new(&mut self.max_kib).range(0..=u32::MAX as u64));
            ui.label(
                RichText::new(tr(lang, "0 means no limit", "٠ يعني بلا حد"))
                    .small()
                    .color(p.muted),
            );
        });
        if self.max_kib != 0 && self.max_kib < self.min_kib {
            ui.colored_label(
                p.danger,
                tr(
                    lang,
                    "Maximum size must be larger than the minimum.",
                    "يجب أن يكون الحد الأقصى أكبر من الحد الأدنى.",
                ),
            );
        }

        let key: FilterKey = (
            self.extension_filter.clone(),
            self.pattern.clone(),
            self.min_kib,
            self.max_kib,
        );
        if self.filter_key.as_ref() != Some(&key) {
            self.recompute_filter();
            self.filter_key = Some(key);
        }
        if self.pattern_invalid {
            ui.colored_label(
                p.danger,
                tr(
                    lang,
                    "Invalid regular expression.",
                    "التعبير النمطي غير صالح.",
                ),
            );
            return false;
        }
        let filtered = self.filtered.clone();
        super::super::reading_row(ui, lang, 28.0, false, |ui| {
            if ui.button(tr(lang, "Select all", "تحديد الكل")).clicked() {
                self.selected.extend(filtered.iter().copied());
            }
            if ui
                .button(tr(lang, "Select none", "إلغاء التحديد"))
                .clicked()
            {
                self.selected.clear();
            }
        });
        let Some(result) = self.result.as_ref() else {
            return false;
        };
        if filtered.is_empty() {
            ui.label(tr(
                lang,
                "No linked files match.",
                "لا توجد ملفات مرتبطة مطابقة.",
            ));
        } else {
            let name_width = (width - 150.0).max(100.0);
            egui::ScrollArea::vertical()
                .id_salt("site_files")
                .max_height(245.0)
                .show_rows(ui, 26.0, filtered.len(), |ui, rows| {
                    for row in rows {
                        let index = filtered[row];
                        let Some(file) = result.files.get(index) else {
                            continue;
                        };
                        ui.push_id(index, |ui| {
                            super::super::reading_row(ui, lang, 24.0, false, |ui| {
                                let mut selected = self.selected.contains(&index);
                                if ui.checkbox(&mut selected, "").changed() {
                                    if selected {
                                        self.selected.insert(index);
                                    } else {
                                        self.selected.remove(&index);
                                    }
                                }
                                ui.add_sized(
                                    [name_width, 24.0],
                                    egui::Label::new(super::display_title(&file.name)).truncate(),
                                )
                                .on_hover_text(file.url.as_str());
                                ui.label(file.bytes.map(format_bytes).unwrap_or_else(|| {
                                    tr(lang, "Size unknown", "الحجم غير معروف")
                                }));
                            });
                        });
                    }
                });
        }
        let selected: Vec<_> = filtered
            .into_iter()
            .filter(|index| self.selected.contains(index))
            .collect();
        let count = selected.len();
        let label = tr(
            lang,
            &format!("Queue selected ({count})"),
            &format!("إضافة الملفات المحددة ({count})"),
        );
        if ghost_button(ui, p, &label, Vec2::new(164.0, 32.0), count != 0).clicked() && count != 0 {
            let _runtime = rt.enter();
            manager.enqueue_batch(
                selected
                    .into_iter()
                    .map(|index| result.files[index].request(&result.page))
                    .collect(),
            );
            self.selected.clear();
            return true;
        }
        false
    }
}

fn error_text(lang: AppLanguage, error: ScanError) -> String {
    match error {
        ScanError::InvalidUrl => tr(
            lang,
            "Enter a valid HTTP or HTTPS URL.",
            "أدخل رابط ويب صالحًا.",
        ),
        ScanError::NetworkSettings => tr(
            lang,
            "Check your proxy and User-Agent settings.",
            "تحقق من إعدادات الوكيل ووكيل المستخدم.",
        ),
        ScanError::Fetch => tr(lang, "Could not read this page.", "تعذّرت قراءة هذه الصفحة."),
        ScanError::PageTooLarge => tr(
            lang,
            "The page exceeds 4 MB.",
            "يتجاوز حجم الصفحة ٤ ميجابايت.",
        ),
    }
}
