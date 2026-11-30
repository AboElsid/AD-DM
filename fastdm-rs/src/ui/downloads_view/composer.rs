use eframe::egui::{self, Margin, RichText, Stroke, Vec2};

use crate::models::{collect_batch_links, AppLanguage, DownloadRequest, MAX_BATCH_LINKS};
use crate::ui::arabic::{localize_quality, tr};
use crate::ui::theme::{ghost_button, gradient_button, segmented, Palette};

const DIRECT: &str = "Direct File (8x)";
const VIDEO: &str = "Auto / Video (MP4)";
const AUDIO: &str = "Audio (MP3)";

pub struct ComposerState {
    open: bool,
    focus_link: bool,
    batch: bool,
    input: String,
    mode: &'static str,
    quality: String,
    trim_start: String,
    trim_end: String,
    subtitles: bool,
    playlist: bool,
}

impl ComposerState {
    pub fn new(quality: String) -> Self {
        Self {
            open: false,
            focus_link: false,
            batch: false,
            input: String::new(),
            mode: VIDEO,
            quality,
            trim_start: String::new(),
            trim_end: String::new(),
            subtitles: false,
            playlist: false,
        }
    }

    pub fn open(&mut self, quality: String) {
        if !self.open && self.input.is_empty() {
            self.quality = quality;
        }
        self.open = true;
        self.focus_link = true;
    }

    pub fn open_link(&mut self, url: String) {
        self.input = url;
        self.batch = false;
        self.open = true;
        self.focus_link = true;
    }

    pub(crate) fn open_import(&mut self, links: Vec<String>) {
        if self.open && !self.input.trim().is_empty() {
            self.input.push('\n');
            self.input.push_str(&links.join("\n"));
        } else {
            self.input = links.join("\n");
        }
        self.batch = true;
        self.open = true;
        self.focus_link = true;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        lang: AppLanguage,
    ) -> Vec<DownloadRequest> {
        if !self.open {
            return Vec::new();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.open = false;
            return Vec::new();
        }
        let mut open = self.open;
        let mut requests = Vec::new();
        egui::Window::new(
            RichText::new(tr(lang, "New download", "تحميل جديد"))
                .size(17.0)
                .strong(),
        )
        .id(egui::Id::new("new_download"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .vscroll(true)
        .max_height((ctx.screen_rect().height() - 90.0).max(220.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.card_border))
                .rounding(10.0)
                .inner_margin(Margin::same(20.0)),
        )
        .show(ctx, |ui| {
            ui.set_width(520.0);
            segmented(
                ui,
                p,
                &mut self.batch,
                &[
                    (false, tr(lang, "Single link", "رابط واحد")),
                    (true, tr(lang, "Batch of links", "دفعة روابط")),
                ],
            );
            ui.add_space(10.0);
            super::super::reading_row(ui, lang, 30.0, false, |ui| {
                if ui.button(tr(lang, "Paste link", "لصق الرابط")).clicked() {
                    let pasted =
                        arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text());
                    if let Ok(pasted) = pasted {
                        self.batch |= collect_batch_links(&pasted).len() > 1;
                        self.input = pasted.trim().to_owned();
                        self.focus_link = true;
                    }
                }
            });
            let label = if self.batch {
                tr(
                    lang,
                    "One HTTP(S) link per line, up to 100.",
                    "رابط في كل سطر، حتى ١٠٠ رابط.",
                )
            } else {
                tr(lang, "Download URL", "رابط التحميل")
            };
            ui.label(RichText::new(label).size(12.5).color(p.muted));
            let edit = if self.batch {
                egui::TextEdit::multiline(&mut self.input).desired_rows(7)
            } else {
                egui::TextEdit::singleline(&mut self.input)
            };
            let response = ui.add(edit.desired_width(f32::INFINITY).hint_text("https://"));
            if std::mem::take(&mut self.focus_link) {
                response.request_focus();
            }

            ui.add_space(8.0);
            if !self.batch {
                self.media_options(ui, p, lang);
            }
            let links = collect_batch_links(&self.input);
            let valid = if self.batch {
                !links.is_empty() && links.len() <= MAX_BATCH_LINKS
            } else {
                links.len() == 1 && !self.input.trim().contains(['\r', '\n'])
            };
            if !valid && !self.input.trim().is_empty() {
                ui.colored_label(
                    p.danger,
                    tr(
                        lang,
                        "Enter a valid HTTP(S) link or batch.",
                        "أدخل رابط HTTP أو HTTPS صالحًا أو دفعة روابط.",
                    ),
                );
            }
            ui.add_space(12.0);
            let label = tr(lang, "Add download", "إضافة التحميل");
            let size = Vec2::new(ui.available_width(), 38.0);
            let clicked = if valid {
                gradient_button(ui, p, &label, size).clicked()
            } else {
                ghost_button(ui, p, &label, size, false);
                false
            };
            let enter = !self.batch
                && response.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if valid && (clicked || enter) {
                requests = links.into_iter().map(|url| self.request(url)).collect();
            }
        });
        self.open = open;
        if !requests.is_empty() {
            self.input.clear();
            self.open = false;
            self.batch = false;
            self.mode = VIDEO;
            self.trim_start.clear();
            self.trim_end.clear();
            self.subtitles = false;
            self.playlist = false;
        }
        requests
    }

    fn media_options(&mut self, ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
        segmented(
            ui,
            p,
            &mut self.mode,
            &[
                (VIDEO, tr(lang, "Video / Auto", "فيديو / تلقائي")),
                (AUDIO, tr(lang, "MP3 audio", "صوت MP3")),
                (DIRECT, tr(lang, "Direct file", "ملف مباشر")),
            ],
        );
        if self.mode == DIRECT {
            return;
        }
        egui::CollapsingHeader::new(tr(lang, "Advanced options", "خيارات متقدمة")).show(ui, |ui| {
            ui.add_space(8.0);
            if self.mode == VIDEO {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(lang, "Quality", "الجودة")).color(p.muted));
                    egui::ComboBox::from_id_salt("download_quality")
                        .selected_text(localize_quality(lang, &self.quality))
                        .show_ui(ui, |ui| {
                            for quality in [
                                "Best Available",
                                "2160p (4K)",
                                "1440p",
                                "1080p",
                                "720p",
                                "480p",
                                "360p",
                            ] {
                                ui.selectable_value(
                                    &mut self.quality,
                                    quality.into(),
                                    localize_quality(lang, quality),
                                );
                            }
                        });
                });
                ui.checkbox(
                    &mut self.subtitles,
                    tr(
                        lang,
                        "Embed Arabic and English subtitles",
                        "دمج ترجمة عربي وإنجليزي",
                    ),
                );
            }
            ui.checkbox(
                &mut self.playlist,
                tr(lang, "Download full playlist", "تحميل قائمة التشغيل كاملة"),
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(lang, "Trim clip", "قص المقطع")).color(p.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.trim_start)
                        .desired_width(65.0)
                        .hint_text("00:00"),
                );
                ui.label(RichText::new(tr(lang, "to", "إلى")).color(p.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.trim_end)
                        .desired_width(65.0)
                        .hint_text("01:30"),
                );
            });
        });
    }

    fn request(&self, url: String) -> DownloadRequest {
        let mode = if self.batch { DIRECT } else { self.mode };
        let mut request = DownloadRequest {
            url,
            mode: mode.into(),
            ..DownloadRequest::default()
        };
        if mode != DIRECT {
            request.quality.clone_from(&self.quality);
            request.trim_start = self.trim_start.trim().into();
            request.trim_end = self.trim_end.trim().into();
            request.playlist = self.playlist;
            request.subtitles = mode == VIDEO && self.subtitles;
        }
        request
    }
}
