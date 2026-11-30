use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::manager::DownloadManager;
use crate::models::{AppLanguage, CompletionAction};
use crate::ui::arabic::tr;

pub fn action_label(lang: AppLanguage, action: CompletionAction) -> String {
    match action {
        CompletionAction::None => tr(lang, "Do nothing", "عدم اتخاذ إجراء"),
        CompletionAction::OpenFile => tr(lang, "Open last file", "فتح آخر ملف"),
        CompletionAction::OpenFolder => tr(lang, "Open last file’s folder", "فتح مجلد آخر ملف"),
        CompletionAction::Sleep => tr(lang, "Sleep", "سكون"),
        CompletionAction::ShutDown => tr(lang, "Shut down", "إيقاف التشغيل"),
    }
}

pub fn queue_action_picker(ui: &mut egui::Ui, lang: AppLanguage, manager: &DownloadManager) {
    let before = manager.queue_completion_action();
    let mut selected = before;
    let use_default = tr(lang, "Use Settings", "استخدام الإعدادات");
    ui.menu_button(
        tr(lang, "When this queue finishes", "عند اكتمال هذه القائمة"),
        |ui| {
            if ui
                .selectable_label(selected.is_none(), use_default)
                .clicked()
            {
                selected = None;
                ui.close_menu();
            }
            for action in CompletionAction::ALL {
                if ui
                    .selectable_label(selected == Some(action), action_label(lang, action))
                    .clicked()
                {
                    selected = Some(action);
                    ui.close_menu();
                }
            }
        },
    );
    if selected != before {
        manager.set_queue_completion_action(selected);
    }
}

#[derive(Default)]
pub struct PowerDialog {
    countdown: Option<(uuid::Uuid, Instant)>,
    result: Option<Receiver<anyhow::Result<()>>>,
    failed: bool,
}

impl PowerDialog {
    pub fn cancel(&mut self, manager: &DownloadManager) {
        if let Some(request) = manager.pending_power_action() {
            manager.claim_power_action(request.id);
        }
        self.countdown = None;
    }

    pub fn show(&mut self, ctx: &egui::Context, lang: AppLanguage, manager: &DownloadManager) {
        if let Some(result) = &self.result {
            match result.try_recv() {
                Ok(result) => {
                    self.result = None;
                    if let Err(error) = result {
                        eprintln!("Queue completion action failed: {error}");
                        self.failed = true;
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.result = None;
                    self.failed = true;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.failed {
            let mut visible = true;
            egui::Window::new(tr(
                lang,
                "Queue completion action",
                "إجراء اكتمال قائمة التحميل",
            ))
            .open(&mut visible)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(tr(
                    lang,
                    "Windows could not complete the power action.",
                    "تعذّر على ويندوز تنفيذ إجراء الطاقة.",
                ));
            });
            self.failed = visible;
        }

        let Some(request) = manager.pending_power_action() else {
            self.countdown = None;
            return;
        };
        if ctx.input(|input| input.viewport().minimized.unwrap_or(false)) {
            if self.countdown.is_some() {
                self.cancel(manager);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            return;
        }
        let deadline = match self.countdown {
            Some((id, deadline)) if id == request.id => deadline,
            _ => {
                let deadline = Instant::now() + Duration::from_secs(30);
                self.countdown = Some((request.id, deadline));
                deadline
            }
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        let seconds = remaining.as_secs_f64().ceil() as u64;
        let message = match request.action {
            CompletionAction::Sleep => tr(
                lang,
                &format!("Windows will sleep in {seconds} seconds."),
                &format!("سيدخل ويندوز في وضع السكون خلال {seconds} ثانية."),
            ),
            _ => tr(
                lang,
                &format!("Windows will shut down in {seconds} seconds."),
                &format!("سيتم إيقاف تشغيل ويندوز خلال {seconds} ثانية."),
            ),
        };
        let mut visible = true;
        let mut cancel = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        egui::Window::new(tr(lang, "Downloads finished", "اكتملت التحميلات"))
            .id(egui::Id::new("queue_completion_countdown"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut visible)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(message);
                cancel |= ui.button(tr(lang, "Cancel", "إلغاء")).clicked();
            });
        if cancel || !visible {
            manager.claim_power_action(request.id);
            self.countdown = None;
        } else if remaining.is_zero() {
            self.countdown = None;
            if let Some(action) = manager.claim_power_action(request.id) {
                let (sender, receiver) = mpsc::channel();
                self.result = Some(receiver);
                let _ = std::thread::Builder::new()
                    .name("queue-power-action".into())
                    .spawn(move || {
                        let _ = sender.send(crate::completion::execute_power_action(action));
                    });
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}
