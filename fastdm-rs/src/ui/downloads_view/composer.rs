use eframe::egui::{self, Margin, RichText, Vec2};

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

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// True while the dialog is open with text the person has typed or pasted.
    pub(crate) fn is_editing(&self) -> bool {
        self.open && !self.input.trim().is_empty()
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
        let screen = ctx.screen_rect();
        let width = (screen.width() - 64.0).clamp(1.0, 480.0);
        egui::Window::new(
            RichText::new(tr(lang, "New download", "تحميل جديد"))
                .size(17.0)
                .strong(),
        )
        .id(egui::Id::new("new_download"))
        .open(&mut open)
        .collapsible(false)
        .auto_sized()
        .default_width(width)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(p.card)
                .rounding(10.0)
                .inner_margin(Margin::same(16.0)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height((screen.height() - 96.0).max(1.0))
                .show(ui, |ui| {
                    segmented(
                        ui,
                        p,
                        &mut self.batch,
                        &[
                            (false, tr(lang, "Single link", "رابط واحد")),
                            (true, tr(lang, "Batch of links", "دفعة روابط")),
                        ],
                    );
                    let label = if self.batch {
                        tr(
                            lang,
                            "One HTTP(S) link per line, up to 100.",
                            "رابط في كل سطر، حتى ١٠٠ رابط.",
                        )
                    } else {
                        tr(lang, "Download URL", "رابط التحميل")
                    };
                    super::super::reading_row(ui, lang, 28.0, false, |ui| {
                        ui.label(RichText::new(label).size(12.5).color(p.muted));
                        if ui.button(tr(lang, "Paste link", "لصق الرابط")).clicked() {
                            let pasted = arboard::Clipboard::new()
                                .and_then(|mut clipboard| clipboard.get_text());
                            if let Ok(pasted) = pasted {
                                self.batch |= collect_batch_links(&pasted).len() > 1;
                                self.input = pasted.trim().to_owned();
                                self.focus_link = true;
                            }
                        }
                    });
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
                    // Stay quiet while a link is still being typed.
                    let typing = response.has_focus() && !self.input.contains('.');
                    if !valid && !self.input.trim().is_empty() && !typing {
                        ui.colored_label(
                            p.danger,
                            tr(
                                lang,
                                "Enter a valid HTTP(S) link or batch.",
                                "أدخل رابط ويب صالحًا أو مجموعة روابط.",
                            ),
                        );
                    }
                    ui.add_space(6.0);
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
                (AUDIO, tr(lang, "MP3 audio", "صوت بصيغة إم بي ٣")),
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
                ui.label(
                    RichText::new(tr(
                        lang,
                        "If this quality is unavailable, the closest one is used.",
                        "إن لم تتوفر هذه الجودة تُستخدم أقرب جودة متاحة.",
                    ))
                    .small()
                    .color(p.muted),
                );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composer_height_follows_batch_and_advanced_options() {
        let ctx = egui::Context::default();
        crate::ui::arabic::install_arabic_font(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.0);
        let p = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        let lang = AppLanguage::Arabic;
        let mut composer = ComposerState::new("Best Available".to_owned());
        composer.open("Best Available".to_owned());
        let frame = |composer: &mut ComposerState, events| {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(840.0, 640.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    composer.show(ctx, p, lang);
                },
            );
            let height = ctx
                .memory(|memory| memory.area_rect(egui::Id::new("new_download")))
                .unwrap()
                .height();
            let advanced = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.text() == tr(lang, "Advanced options", "خيارات متقدمة") =>
                {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            });
            (height, advanced)
        };
        frame(&mut composer, vec![]);
        let (single, advanced) = frame(&mut composer, vec![]);
        let advanced = advanced.unwrap();
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &mut composer,
            vec![egui::Event::PointerMoved(advanced), click(advanced, true)],
        );
        frame(&mut composer, vec![click(advanced, false)]);
        let (expanded, advanced) = frame(&mut composer, vec![]);
        assert!(
            expanded > single + 50.0,
            "closed {single}, expanded {expanded}"
        );
        let advanced = advanced.unwrap();
        frame(
            &mut composer,
            vec![egui::Event::PointerMoved(advanced), click(advanced, true)],
        );
        frame(&mut composer, vec![click(advanced, false)]);
        let (collapsed, _) = frame(&mut composer, vec![]);
        assert!(
            (collapsed - single).abs() < 2.0,
            "closed {single}, collapsed {collapsed}"
        );
        composer.batch = true;
        let (batch, _) = frame(&mut composer, vec![]);
        composer.batch = false;
        let (single_again, _) = frame(&mut composer, vec![]);
        assert!(single < 350.0, "Single-link dialog is {single} points tall");
        assert!(batch > single + 30.0, "single {single}, batch {batch}");
        assert!(
            (single_again - single).abs() < 2.0,
            "single {single}, reopened {single_again}"
        );
    }
}
