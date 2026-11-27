use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Margin, RichText, Rounding, Stroke};

use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadTask};
use crate::ui::arabic::tr;
use crate::ui::theme::{paint_icon, with_alpha, Icon, Palette};

pub struct ComposerState {
    pub url_input: String,
    pub mode: String,
    pub quality: String,
    pub trim_start: String,
    pub trim_end: String,
    pub subtitles: bool,
    pub playlist: bool,
    pub show_advanced: bool,
    pub search_query: String,
}

impl ComposerState {
    pub fn new(default_quality: String) -> Self {
        Self {
            url_input: String::new(),
            mode: "Auto / Video (MP4)".to_string(),
            quality: default_quality,
            trim_start: String::new(),
            trim_end: String::new(),
            subtitles: false,
            playlist: false,
            show_advanced: false,
            search_query: String::new(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_downloads_view(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    composer: &mut ComposerState,
    tasks: &[DownloadTask],
    manager: &Arc<DownloadManager>,
    rt_handle: &tokio::runtime::Handle,
    on_submit: &mut bool,
) {
    command_bar(ui, p, lang, composer, on_submit);
    ui.add_space(12.0);
    options_row(ui, p, lang, composer);

    if composer.show_advanced {
        ui.add_space(10.0);
        egui::Frame::none()
            .fill(p.card)
            .stroke(Stroke::new(1.0_f32, p.card_border))
            .rounding(12.0)
            .inner_margin(Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tr(lang, "Trim clip", "قص المقطع")).size(12.5).color(p.muted));
                    ui.add_sized(
                        [64.0, 28.0],
                        egui::TextEdit::singleline(&mut composer.trim_start)
                            .vertical_align(egui::Align::Center)
                            .hint_text("00:00"),
                    );
                    ui.label(RichText::new(tr(lang, "to", "إلى")).size(12.5).color(p.muted));
                    ui.add_sized(
                        [64.0, 28.0],
                        egui::TextEdit::singleline(&mut composer.trim_end)
                            .vertical_align(egui::Align::Center)
                            .hint_text("01:30"),
                    );
                    ui.add_space(16.0);
                    ui.checkbox(&mut composer.subtitles, tr(lang, "Embed subtitles (AR/EN)", "دمج الترجمة (عربي/إنجليزي)"));
                    ui.checkbox(&mut composer.playlist, tr(lang, "Download full playlist", "تحميل قائمة التشغيل كاملة"));
                });
            });
    }

    ui.add_space(28.0);

    let q = composer.search_query.trim().to_lowercase();
    let visible: Vec<&DownloadTask> = tasks
        .iter()
        .filter(|t| q.is_empty() || t.title.to_lowercase().contains(&q))
        .collect();

    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(lang, "Queue", "قائمة التحميل")).size(15.0).strong().color(p.text));
        ui.label(RichText::new(format!("{}", visible.len())).size(13.0).color(p.muted));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new(tr(lang, "Clear finished", "مسح المكتمل")).size(12.5).color(p.muted))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                )
                .clicked()
            {
                manager.clear_finished();
            }

            let has_running = tasks.iter().any(|t| t.state == "running");
            let has_paused = tasks.iter().any(|t| t.state == "paused");
            if has_paused {
                if ui
                    .add(
                        egui::Button::new(RichText::new(tr(lang, "Resume all", "استكمال الكل")).size(12.5).color(p.success))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    let _guard = rt_handle.enter();
                    manager.resume_all();
                }
            }
            if has_running {
                if ui
                    .add(
                        egui::Button::new(RichText::new(tr(lang, "Pause all", "إيقاف الكل")).size(12.5).color(Color32::from_rgb(250, 204, 21)))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    manager.pause_all();
                }
            }

            egui::Frame::none()
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.card_border))
                .rounding(10.0)
                .inner_margin(Margin::symmetric(10.0, 3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (irect, _) = ui.allocate_exact_size(egui::vec2(16.0, 24.0), egui::Sense::hover());
                        paint_icon(ui.painter(), Icon::Search, irect.center(), 6.5, p.muted);
                        ui.add_sized(
                            [200.0, 24.0],
                            egui::TextEdit::singleline(&mut composer.search_query)
                                .frame(false)
                                .vertical_align(egui::Align::Center)
                                .hint_text(tr(lang, "Search by title", "بحث بالاسم")),
                        );
                    });
                });
        });
    });

    ui.add_space(12.0);

    if visible.is_empty() {
        let avail_h = ui.available_height();
        let (title, hint) = if tasks.is_empty() {
            (
                tr(lang, "Drop a link.", "حط اللينك هنا."),
                tr(
                    lang,
                    "Videos, audio, or any file. Paste above, or send from your browser.",
                    "فيديو أو صوت أو أي ملف. الصق الرابط فوق أو ابعته من المتصفح.",
                ),
            )
        } else {
            (
                tr(lang, "Nothing matches.", "لا توجد نتائج."),
                tr(lang, "Try a different title, or clear the search.", "جرب كلمة بحث تانية أو امسح البحث."),
            )
        };
        ui.vertical_centered(|ui| {
            ui.add_space((avail_h * 0.18).max(12.0));
            ui.label(RichText::new(title).size(38.0).strong().color(with_alpha(p.text, 230)));
            ui.add_space(2.0);
            ui.label(RichText::new(hint).size(13.5).color(p.muted));
        });
        return;
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        for task in visible {
            download_band(ui, p, lang, task, manager, rt_handle);
            ui.add_space(8.0);
        }
    });
}

fn command_bar(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, composer: &mut ComposerState, on_submit: &mut bool) {
    let id = egui::Id::new("fastdm_url_input");
    let focused = ui.memory(|m| m.has_focus(id));
    let (sw, sc) = if focused { (1.5_f32, p.accent) } else { (1.0_f32, p.card_border) };

    let out = egui::Frame::none()
        .fill(p.input_bg)
        .stroke(Stroke::new(sw, sc))
        .rounding(18.0)
        .inner_margin(Margin::symmetric(16.0, 9.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (irect, _) = ui.allocate_exact_size(egui::vec2(26.0, 46.0), egui::Sense::hover());
                paint_icon(
                    ui.painter(),
                    Icon::Globe,
                    irect.center(),
                    9.0,
                    if focused { p.accent } else { p.muted },
                );

                let w = (ui.available_width() - 76.0 - 132.0 - 16.0).max(120.0);
                let resp = ui.add_sized(
                    [w, 46.0],
                    egui::TextEdit::singleline(&mut composer.url_input)
                        .id(id)
                        .frame(false)
                        .font(FontId::proportional(16.0))
                        .vertical_align(egui::Align::Center)
                        .hint_text(tr(lang, "Paste a link to start downloading", "الصق رابط الفيديو أو الملف هنا...")),
                );

                if ui
                    .add_sized(
                        [76.0, 46.0],
                        egui::Button::new(RichText::new(tr(lang, "Paste", "لصق")).size(13.5).color(p.text))
                            .fill(p.card)
                            .rounding(13.0),
                    )
                    .clicked()
                {
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        if let Ok(txt) = cb.get_text() {
                            composer.url_input = txt.trim().to_string();
                        }
                    }
                }

                let dl = egui::Button::new(RichText::new(tr(lang, "Download", "تحميل")).size(14.0).strong().color(Color32::WHITE))
                    .fill(p.accent_btn)
                    .stroke(Stroke::NONE)
                    .rounding(13.0);
                if ui.add_sized([132.0, 46.0], dl).clicked() {
                    *on_submit = true;
                }
                resp
            })
            .inner
        });

    if focused {
        ui.painter().rect_stroke(
            out.response.rect.expand(3.0),
            21.0,
            Stroke::new(3.0_f32, with_alpha(p.accent, 34)),
        );
    }
    let resp = out.inner;
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        *on_submit = true;
    }
}

fn options_row(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, composer: &mut ComposerState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        ui.add_space(6.0);
        for (value, en, ar) in [
            ("Auto / Video (MP4)", "Video", "فيديو"),
            ("Audio (MP3)", "Audio", "صوت"),
            ("Direct File (8x)", "Direct file", "ملف مباشر"),
        ] {
            if text_tab(ui, p, &tr(lang, en, ar), composer.mode == value) {
                composer.mode = value.to_string();
            }
        }

        ui.add_space(4.0);
        ui.add_enabled_ui(composer.mode == "Auto / Video (MP4)", |ui| {
            ui.label(RichText::new(tr(lang, "Quality", "الجودة")).size(12.5).color(p.muted));
            egui::ComboBox::from_id_salt("qual_cb")
                .selected_text(crate::ui::arabic::localize_quality(lang, &composer.quality))
                .show_ui(ui, |ui| {
                    for opt in ["Best Available", "2160p (4K)", "1440p", "1080p", "720p", "480p", "360p"] {
                        let lbl = crate::ui::arabic::localize_quality(lang, opt);
                        ui.selectable_value(&mut composer.quality, opt.to_string(), lbl);
                    }
                });
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if composer.show_advanced {
                tr(lang, "Hide options", "إخفاء الخيارات")
            } else {
                tr(lang, "Trim, subtitles, playlist", "قص، ترجمة، قائمة تشغيل")
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(label).size(12.5).color(p.accent))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                )
                .clicked()
            {
                composer.show_advanced = !composer.show_advanced;
            }
        });
    });
}

fn text_tab(ui: &mut egui::Ui, p: Palette, label: &str, selected: bool) -> bool {
    let font = FontId::proportional(14.0);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text).size().x;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(tw, 30.0), egui::Sense::click());
    let hovered = resp.hovered();
    let col = if selected { p.text } else if hovered { p.text } else { p.muted };
    let painter = ui.painter();
    painter.text(
        egui::pos2(rect.left(), rect.center().y - 1.0),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        col,
    );
    if selected {
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(rect.left(), rect.bottom() - 2.0), egui::vec2(tw, 2.0)),
            1.0,
            p.accent,
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn download_band(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    manager: &Arc<DownloadManager>,
    rt_handle: &tokio::runtime::Handle,
) {
    let h = 70.0_f32;
    let (rect, row_resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    let painter = ui.painter().clone();

    let running = task.state == "running";
    let paused = task.state == "paused";
    let mut done = task.state == "done";
    let mut failed = task.state == "error";
    let prog = (task.progress as f32).clamp(0.0, 1.0);

    let resolved_file = if done {
        if !task.file_path.is_empty() && std::path::Path::new(&task.file_path).exists() {
            Some(task.file_path.clone())
        } else {
            find_downloaded_file(&task.save_dir, &task.title)
        }
    } else {
        None
    };
    let file_missing = done && resolved_file.is_none();
    if file_missing {
        done = false;
        failed = true;
    }

    if done && row_resp.double_clicked() {
        if let Some(ref target) = resolved_file {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", target])
                    .creation_flags(0x08000000)
                    .spawn();
            }
        }
    }

    let (kind_icon, kind_color) = if task.badge.contains("DIRECT") {
        (Icon::File, p.success)
    } else if task.badge.contains("MP3") {
        (Icon::Audio, Color32::from_rgb(196, 150, 250))
    } else {
        (Icon::Video, p.accent)
    };
    let state_color = if done {
        p.success
    } else if failed {
        p.danger
    } else {
        p.accent
    };

    painter.rect_filled(rect, 14.0, p.card);

    if running && prog > 0.0 {
        let sw = rect.width() * prog;
        let left_r = 14.0_f32.min(sw / 2.0);
        let right_r = if prog > 0.985 { 14.0 } else { 0.0 };
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(sw, h)),
            Rounding { nw: left_r, sw: left_r, ne: right_r, se: right_r },
            with_alpha(p.accent, 36),
        );
        if prog < 0.985 && sw > 4.0 {
            let x = rect.left() + sw;
            painter.line_segment(
                [egui::pos2(x, rect.top() + 9.0), egui::pos2(x, rect.bottom() - 9.0)],
                Stroke::new(6.0_f32, with_alpha(p.accent, 40)),
            );
            painter.line_segment(
                [egui::pos2(x, rect.top() + 9.0), egui::pos2(x, rect.bottom() - 9.0)],
                Stroke::new(2.0_f32, p.accent),
            );
        }
    } else if done {
        painter.rect_filled(rect, 14.0, with_alpha(p.success, 14));
    } else if failed {
        painter.rect_filled(rect, 14.0, with_alpha(p.danger, 18));
    }

    let border = if hovered { with_alpha(p.accent, 110) } else { p.card_border };
    painter.rect_stroke(rect, 14.0, Stroke::new(1.0_f32, border));

    let cy = rect.center().y;

    painter.circle_filled(egui::pos2(rect.left() + 38.0, cy), 20.0, with_alpha(kind_color, 30));
    paint_icon(&painter, kind_icon, egui::pos2(rect.left() + 38.0, cy), 8.5, kind_color);

    let text_x = rect.left() + 72.0;
    let text_w = (rect.width() - 72.0 - 210.0).max(80.0);
    let display_title = crate::ui::arabic::shape_arabic(&task.title);
    let mut job = egui::text::LayoutJob::simple_singleline(display_title, FontId::proportional(15.0), p.text);
    job.wrap.max_width = text_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let title_galley = ui.fonts(|f| f.layout_job(job));
    painter.galley(egui::pos2(text_x, rect.top() + 14.0), title_galley, p.text);

    let badge_g = painter.layout_no_wrap(task.badge.clone(), FontId::proportional(11.0), kind_color);
    let badge_w = badge_g.size().x;
    painter.galley(egui::pos2(text_x, rect.top() + 40.0), badge_g, kind_color);

    let status_col = if failed { p.danger } else if done { p.success } else { p.muted };
    let display_status = if file_missing {
        tr(lang, "File missing (moved or deleted) — click Resume to re-download", "الملف غير موجود (تم حذفه أو نقله) — اضغط استكمال لإعادة التحميل")
    } else {
        crate::ui::arabic::localize_status(lang, &task.status)
    };
    let mut sjob = egui::text::LayoutJob::simple_singleline(display_status, FontId::proportional(12.0), status_col);
    sjob.wrap.max_width = (text_w - badge_w - 10.0).max(40.0);
    sjob.wrap.max_rows = 1;
    sjob.wrap.break_anywhere = true;
    sjob.wrap.overflow_character = Some('…');
    let status_galley = ui.fonts(|f| f.layout_job(sjob));
    painter.galley(egui::pos2(text_x + badge_w + 10.0, rect.top() + 39.0), status_galley, status_col);

    painter.text(
        egui::pos2(rect.right() - 22.0, cy),
        egui::Align2::RIGHT_CENTER,
        format!("{}%", (prog * 100.0).round() as i32),
        FontId::proportional(26.0),
        if running { p.text } else { state_color },
    );

    if hovered || paused {
        let mut x = rect.right() - 22.0 - 78.0;
        let mut slot = |ui: &mut egui::Ui, icon: Icon, color: Color32, tip: &str, key: &str| -> bool {
            let r = egui::Rect::from_min_size(egui::pos2(x - 32.0, cy - 16.0), egui::vec2(32.0, 32.0));
            x -= 36.0;
            band_button(ui, &painter, p, r, egui::Id::new(&task.id).with(key), icon, color, tip)
        };

        if running {
            if slot(ui, Icon::Close, p.danger, &tr(lang, "Cancel", "إلغاء"), "cancel") {
                manager.cancel_task(&task.id);
            }
            if slot(ui, Icon::Pause, Color32::from_rgb(250, 204, 21), &tr(lang, "Pause", "إيقاف مؤقت"), "pause") {
                manager.pause_task(&task.id);
            }
        } else {
            if slot(ui, Icon::Trash, p.danger, &tr(lang, "Remove", "حذف"), "remove") {
                manager.remove_task(&task.id);
            }
            if (paused || failed) && slot(ui, Icon::Video, p.success, &tr(lang, "Resume download", "استكمال التحميل"), "resume") {
                let _guard = rt_handle.enter();
                manager.resume_task(&task.id);
            }
        }
        if done && slot(ui, Icon::Folder, p.accent, &tr(lang, "Open folder", "فتح المجلد"), "folder") {
            let _ = std::process::Command::new("explorer").arg(&task.save_dir).spawn();
        }
        if slot(ui, Icon::Copy, p.accent, &tr(lang, "Copy link", "نسخ الرابط"), "copy") {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set_text(task.url.clone());
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn band_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    p: Palette,
    rect: egui::Rect,
    id: egui::Id,
    icon: Icon,
    color: Color32,
    tip: &str,
) -> bool {
    let r = ui.interact(rect, id, egui::Sense::click());
    let hov = r.hovered();
    if hov {
        painter.rect_filled(rect, 9.0, with_alpha(color, 32));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(painter, icon, rect.center(), 8.0, if hov { color } else { p.muted });
    let clicked = r.clicked();
    r.on_hover_text(tip);
    clicked
}

fn find_downloaded_file(save_dir: &str, title: &str) -> Option<String> {
    let entries = std::fs::read_dir(save_dir).ok()?;
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric() || (*c as u32 >= 0x0600 && *c as u32 <= 0x06FF))
            .flat_map(|c| c.to_lowercase())
            .collect()
    };
    let needle = norm(title);
    if needle.is_empty() {
        return None;
    }
    let short_needle: String = needle.chars().take(18).collect();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let hay = norm(stem);
                if hay == needle || hay.contains(&short_needle) || needle.contains(&hay) {
                    return Some(path.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}
