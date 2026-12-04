use std::{collections::HashSet, sync::Arc};

use eframe::egui::{self, Vec2};

use super::task_row::display_title;
use crate::{
    manager::DownloadManager,
    models::{AppLanguage, DownloadTask},
    ui::{
        arabic::tr,
        theme::{ghost_button, Palette},
    },
};

#[derive(Default)]
pub(in crate::ui) struct ProgressWindows {
    open: HashSet<String>,
    started: HashSet<String>,
}

impl ProgressWindows {
    pub(super) fn open_button(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        lang: AppLanguage,
        task: &DownloadTask,
        enabled: bool,
    ) {
        if matches!(task.state.as_str(), "running" | "queued" | "paused")
            && ghost_button(
                ui,
                p,
                &tr(lang, "Progress window", "نافذة التقدم"),
                Vec2::new(128.0, 36.0),
                enabled,
            )
            .clicked()
            && !self.open.insert(task.id.clone())
        {
            ui.ctx()
                .send_viewport_cmd_to(viewport_id(&task.id), egui::ViewportCommand::Focus);
        }
    }

    #[cfg(windows)]
    pub(in crate::ui) fn show_in_background(
        &mut self,
        ctx: &egui::Context,
        settings: &crate::models::AppSettings,
        manager: &Arc<DownloadManager>,
        rt: &tokio::runtime::Handle,
    ) {
        self.show(
            ctx,
            crate::ui::theme::palette(settings.theme),
            settings.language,
            &manager.queue_state().tasks,
            manager,
            rt,
        );
    }

    pub(in crate::ui) fn show(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        lang: AppLanguage,
        tasks: &[DownloadTask],
        manager: &Arc<DownloadManager>,
        rt: &tokio::runtime::Handle,
    ) {
        self.open_new_downloads(tasks);
        let open_count = self.open.len();
        self.open.retain(|id| {
            tasks
                .iter()
                .find(|task| task.id == *id)
                .is_some_and(|task| show_window(ctx, p, lang, task, manager, rt))
        });
        if self.open.len() < open_count {
            // egui removes the native window on the next parent frame.
            ctx.request_repaint();
        }
    }

    fn open_new_downloads(&mut self, tasks: &[DownloadTask]) {
        for task in tasks.iter().filter(|task| task.state == "running") {
            if self.started.insert(task.id.clone()) {
                self.open.insert(task.id.clone());
            }
        }
        if self.started.len() > tasks.len() {
            let current: HashSet<_> = tasks.iter().map(|task| task.id.as_str()).collect();
            self.started.retain(|id| current.contains(id.as_str()));
        }
    }
}

fn viewport_id(id: &str) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("download_progress", id))
}

fn show_window(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    manager: &Arc<DownloadManager>,
    rt: &tokio::runtime::Handle,
) -> bool {
    let id = viewport_id(&task.id);
    let filename = display_title(&task.title);
    let title = format!("AD-DM — {filename}");
    let builder = egui::ViewportBuilder::default()
        .with_title(&title)
        .with_inner_size([560.0, super::progress_panel::COLLAPSED_HEIGHT])
        .with_min_inner_size([460.0, super::progress_panel::COLLAPSED_HEIGHT])
        .with_decorations(false)
        .with_resizable(false)
        .with_maximize_button(false);
    ctx.show_viewport_immediate(id, builder, |ctx, class| {
        let render = |ui: &mut egui::Ui| {
            super::progress_panel::render(ui, p, lang, task, manager, rt);
        };
        if class == egui::ViewportClass::Embedded {
            let mut open = true;
            egui::Window::new(&title)
                .id(id.0)
                .default_width(520.0)
                .open(&mut open)
                .show(ctx, render);
            return open;
        }
        if ctx.input(|input| input.viewport().close_requested())
            || ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            || super::progress_chrome::show(ctx, p, lang, &filename)
        {
            return false;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(20.0, 10.0)),
            )
            .show(ctx, render);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_on_start_and_respects_manual_close_after_resume() {
        let mut task: DownloadTask = serde_json::from_value(serde_json::json!({
            "id": "fixture", "url": "https://example.test/file", "title": "Fixture",
            "badge": "DIRECT RUST", "state": "queued", "status": "Queued",
            "progress": 0.0, "save_dir": "Downloads"
        }))
        .unwrap();
        let mut windows = ProgressWindows::default();

        windows.open_new_downloads(std::slice::from_ref(&task));
        assert!(windows.open.is_empty());
        task.state = "running".into();
        windows.open_new_downloads(std::slice::from_ref(&task));
        assert!(windows.open.remove(&task.id));
        windows.open_new_downloads(std::slice::from_ref(&task));
        assert!(windows.open.is_empty());

        task.state = "paused".into();
        windows.open_new_downloads(std::slice::from_ref(&task));
        task.state = "running".into();
        windows.open_new_downloads(std::slice::from_ref(&task));
        assert!(windows.open.is_empty());

        task.id = "next-download".into();
        windows.open_new_downloads(std::slice::from_ref(&task));
        assert!(windows.open.contains(&task.id));
    }
}
