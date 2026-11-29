//! The settings window, a process of its own, so the background process never holds a graphics context. One window
//! at a time; it saves through the settings use case and tells the background process to watch with the new settings.
//! Its message window lets the background process close it on exit, and a second launch bring it to the front.

use std::error::Error;
use std::path::PathBuf;
use std::process::{Command as Process, ExitCode};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use alerts_application::{SaveSettingsError, SettingsKeeper, Webhook};
use alerts_infrastructure::{SettingsFile, StatusFile, WebhookSender, WindowFile, http_client};
use alerts_interfaces::{
    Notice, SettingsForm, SettingsWindow, TestState, WINDOW_SIZE, WindowAction, apply_look, install_system_font,
    problem_text,
};
use eframe::egui;
use platform_windows::{
    AppMessage, MessageWindow, PostError, SingleInstanceGuard, open_url, post_to, roaming_app_data,
    set_start_with_windows, starts_with_windows, system_fonts,
};

use crate::popup::leave_running;
use crate::{AUTOSTART_ARG, AppFiles, BACKGROUND_CLASS, PopupNotifier};

/// Keeps the window to one.
const MUTEX: &str = r"Local\JapanDisasterAlerts.Settings";
/// The settings window's message window, which the background process and a second launch post to.
pub const SETTINGS_CLASS: &str = "JapanDisasterAlerts.Settings";
const STATUS_EVERY: Duration = Duration::from_secs(1);
const SOURCE_URL: &str = "https://github.com/tienduc120/japan-disaster-alerts";
const AUTHOR_URL: &str = "https://github.com/tienduc120";

/// What a message from another process asks of the open window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowRequest {
    /// The background process is exiting, and the window would only show a program that no longer runs.
    Close,
    /// The person opened the settings again.
    Front,
}

const fn request_for(message: AppMessage) -> Option<WindowRequest> {
    match message {
        AppMessage::Quit => Some(WindowRequest::Close),
        AppMessage::ShowSettings => Some(WindowRequest::Front),
        AppMessage::Reload | AppMessage::Wake => None,
    }
}

/// Opens the settings window and runs it until it is closed. When it is already open, brings that one to the front.
pub fn run_settings_window() -> ExitCode {
    let Ok(Some(_guard)) = SingleInstanceGuard::acquire(MUTEX) else {
        if let Err(error) = post_to(SETTINGS_CLASS, AppMessage::ShowSettings) {
            tracing::debug!(error = %error, "the open settings window could not be brought to the front");
        }
        return ExitCode::SUCCESS;
    };
    let (Ok(config), Ok(exe)) = (roaming_app_data(), std::env::current_exe()) else {
        return ExitCode::FAILURE;
    };
    let files = AppFiles::under(&config);
    let settings = SettingsFile::new(files.settings.clone())
        .load_now()
        .ok()
        .flatten()
        .unwrap_or_default();
    let start = starts_with_windows().unwrap_or(false);
    // A look that cannot be read follows Windows: it is not worth stopping the window for.
    let theme = WindowFile::new(files.window.clone()).theme().ok().flatten();
    let window = SettingsWindow::new(SettingsForm::new(settings, start), env!("CARGO_PKG_VERSION"), theme);
    let title = window.title();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(WINDOW_SIZE)
            .with_resizable(false)
            .with_maximize_button(false),
        centered: true,
        // The window brings its own font; eframe would only warn about the ones it is missing.
        system_font_fallback: false,
        ..eframe::NativeOptions::default()
    };
    let started = eframe::run_native(
        title,
        options,
        Box::new(move |creation| {
            match system_fonts() {
                Ok(folder) => install_system_font(&creation.egui_ctx, &folder)?,
                Err(error) => tracing::warn!(error = %error, "the system fonts could not be found"),
            }
            apply_look(&creation.egui_ctx);
            let mut app = SettingsApp::new(window, files, exe);
            app.listen(&creation.egui_ctx);
            Ok(Box::new(app))
        }),
    );
    if started.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

struct SettingsApp {
    window: SettingsWindow,
    files: AppFiles,
    exe: PathBuf,
    status: StatusFile,
    read_at: Option<Instant>,
    title: &'static str,
    webhook_test: Option<Receiver<Result<(), String>>>,
    /// The requests of other processes, and the window that receives them, alive as long as the app.
    requests: Option<(Receiver<WindowRequest>, MessageWindow)>,
}

impl SettingsApp {
    fn new(window: SettingsWindow, files: AppFiles, exe: PathBuf) -> Self {
        Self {
            title: window.title(),
            status: StatusFile::new(files.status.clone()),
            window,
            files,
            exe,
            read_at: None,
            webhook_test: None,
            requests: None,
        }
    }

    /// Makes the message window on this thread, which the window's own loop pumps, and wakes the window for each
    /// request. Without it the window still works, but stays open after an exit from the tray.
    fn listen(&mut self, ctx: &egui::Context) {
        let (sender, received) = mpsc::channel();
        let ctx = ctx.clone();
        let window = MessageWindow::new(SETTINGS_CLASS, move |message| {
            if let Some(request) = request_for(message)
                && sender.send(request).is_ok()
            {
                ctx.request_repaint();
            }
        });
        match window {
            Ok(window) => self.requests = Some((received, window)),
            Err(error) => tracing::warn!(error = %error, "the settings window cannot be reached by the background"),
        }
    }

    fn serve_requests(&self, ctx: &egui::Context) {
        let Some((received, _)) = &self.requests else { return };
        while let Ok(request) = received.try_recv() {
            match request {
                WindowRequest::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                WindowRequest::Front => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
    }

    /// Reads the background process's status about once a second.
    fn refresh_status(&mut self) {
        if self.read_at.is_some_and(|at| at.elapsed() < STATUS_EVERY) {
            return;
        }
        self.read_at = Some(Instant::now());
        self.window.show_status(self.status.read().ok().flatten());
    }

    fn poll_webhook_test(&mut self) {
        let Some(result) = self.webhook_test.as_ref().and_then(|receiver| receiver.try_recv().ok()) else {
            return;
        };
        self.webhook_test = None;
        self.window.form.webhook_test = match result {
            Ok(()) => TestState::Passed,
            Err(reason) => TestState::Failed(reason),
        };
    }

    fn act(&mut self, action: WindowAction, ctx: &egui::Context) {
        match action {
            WindowAction::Save => self.save_settings(),
            WindowAction::TestWebhook => self.test_webhook(),
            WindowAction::TestPopup => self.test_popup(),
            WindowAction::Exit => {
                tell_background(&self.exe, AppMessage::Quit);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            WindowAction::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            WindowAction::OpenSource => open_link(SOURCE_URL),
            WindowAction::OpenAuthor => open_link(AUTHOR_URL),
            WindowAction::SetTheme(theme) => {
                if let Err(error) = WindowFile::new(self.files.window.clone()).set_theme(theme) {
                    tracing::warn!(error = %error, "the theme could not be kept for next time");
                }
            }
        }
    }

    /// Saves through the use case, which refuses settings with a problem and leaves the file as it was; then the
    /// start with Windows, then the background process watches with what was saved.
    fn save_settings(&mut self) {
        let form = &mut self.window.form;
        let settings = form.settings();
        let keeper = SettingsKeeper::new(SettingsFile::new(self.files.settings.clone()));
        let saved = match tokio::runtime::Builder::new_current_thread().build() {
            Ok(runtime) => runtime.block_on(keeper.save(&settings)),
            Err(error) => {
                form.notice = Some(Notice::Failed(error.to_string()));
                return;
            }
        };
        match saved {
            Ok(_) => {}
            Err(SaveSettingsError::Invalid(problems)) => return form.refuse(&problems),
            Err(SaveSettingsError::Store(error)) => {
                form.notice = Some(Notice::Failed(describe(&error)));
                return;
            }
        }
        if let Err(error) = set_start_with_windows(form.start_with_windows) {
            form.notice = Some(Notice::Failed(describe(&error)));
            form.start_with_windows = starts_with_windows().unwrap_or(false);
        }
        tell_background(&self.exe, AppMessage::Reload);
        if !matches!(form.notice, Some(Notice::Failed(_))) {
            form.mark_saved();
        }
    }

    /// Posts a test message from a thread of its own, since a webhook that is down takes a while to give up.
    fn test_webhook(&mut self) {
        let form = &mut self.window.form;
        let webhook = match Webhook::parse(&form.draft.webhook) {
            Ok(webhook) => webhook,
            Err(problem) => {
                form.webhook_test = TestState::Failed(problem_text(&problem, form.language()));
                return;
            }
        };
        let (sender, receiver) = mpsc::channel();
        let started = platform_task::spawn_thread("webhook-test", move || {
            let result = test_message(&webhook);
            if sender.send(result).is_err() {
                tracing::debug!("the window closed before the webhook test ended");
            }
        });
        match started {
            Ok(_) => {
                form.webhook_test = TestState::Testing;
                self.webhook_test = Some(receiver);
            }
            Err(error) => form.webhook_test = TestState::Failed(error.to_string()),
        }
    }

    fn test_popup(&mut self) {
        let text = "This is a test of the pop-up. It is not an alert.\nポップアップのテストです。警報ではありません。";
        self.window.form.popup_test =
            match PopupNotifier::new(self.exe.clone()).show("Japan Disaster Alerts: test", text) {
                Ok(()) => TestState::Passed,
                Err(error) => TestState::Failed(describe(&error)),
            };
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.refresh_status();
        self.poll_webhook_test();
        self.serve_requests(ui.ctx());
        let actions = self.window.show(ui);
        let ctx = ui.ctx().clone();
        for action in actions {
            self.act(action, &ctx);
        }
        if self.window.title() != self.title {
            self.title = self.window.title();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.title.to_owned()));
        }
        ctx.request_repaint_after(STATUS_EVERY);
    }
}

fn test_message(webhook: &Webhook) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let client = http_client().map_err(|error| describe(&error))?;
    let sender = WebhookSender::new(webhook, client).map_err(|error| describe(&error))?;
    runtime.block_on(sender.send_test()).map_err(|error| describe(&error))
}

/// Tells the background process; when it is not running, starts it quietly, so a save is watched at once.
fn tell_background(exe: &PathBuf, message: AppMessage) {
    match post_to(BACKGROUND_CLASS, message) {
        Ok(()) => {}
        Err(PostError::NotRunning) if message == AppMessage::Reload => {
            match Process::new(exe).arg(AUTOSTART_ARG).spawn() {
                Ok(child) => leave_running(child, "background"),
                Err(error) => tracing::error!(error = %error, "the background process could not be started"),
            }
        }
        Err(error) => tracing::debug!(error = %error, ?message, "the background process was not told"),
    }
}

fn open_link(url: &str) {
    if let Err(error) = open_url(url) {
        tracing::warn!(error = %error, "the link could not be opened");
    }
}

/// An error and its causes, as a person reads them.
fn describe(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(inner) = cause {
        text = format!("{text}: {inner}");
        cause = inner.source();
    }
    text
}

#[cfg(test)]
mod tests;
