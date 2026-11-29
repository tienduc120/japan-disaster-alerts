//! The background process: one per user, with the tray icon, the engine on a thread of its own, and the message loop
//! the settings window and a second launch post to.

use std::cell::RefCell;
use std::fs::File;
use std::path::PathBuf;
use std::process::{Command as Process, ExitCode};
use std::rc::{Rc, Weak};
use std::sync::Mutex;

use alerts_application::Settings;
use alerts_infrastructure::{HistoryFile, OldProgram, SettingsFile};
use alerts_interfaces::{TrayChoice, tray_menu, tray_tooltip};
use platform_windows::{
    AppMessage, MenuItem, MessageWindow, PostError, SingleInstanceGuard, Tray, TrayEvent, TrayIcon, end_message_loop,
    old_program_starts_with_windows, post_to, roaming_app_data, show_message_box, trim_working_set,
};
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio_util::sync::CancellationToken;

use crate::popup::leave_running;
use crate::{AppFiles, Command, Engine, PopupNotifier, SETTINGS_ARG, SETTINGS_CLASS};

/// Keeps the background process to one per user.
const MUTEX: &str = r"Local\JapanDisasterAlerts.Background";
/// The message window a second launch and the settings window post to.
pub const BACKGROUND_CLASS: &str = "JapanDisasterAlerts.Messages";
const TRAY_ICON: TrayIcon = TrayIcon(2);

#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error("could not check for a running copy")]
    Instance(#[source] platform_windows::SingleInstanceError),
    #[error("could not find the folder for the program's files")]
    Folder(#[source] platform_windows::KnownFolderError),
    #[error("could not make the folder for the program's files")]
    MakeFolder(#[source] std::io::Error),
    #[error("could not find the program's own path")]
    Exe(#[source] std::io::Error),
    #[error("could not start the engine")]
    Engine(#[source] std::io::Error),
    #[error("could not make the message window")]
    MessageWindow(#[source] platform_windows::CreateMessageWindowError),
}

/// Runs the background process until it is told to exit. A start by Windows (`autostart`) shows nothing; any other
/// start shows the settings, the running copy's when there is one.
pub fn run_background(autostart: bool) -> ExitCode {
    match start(autostart) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %error, "the background process could not start");
            show_message_box(
                "Japan Disaster Alerts",
                &format!("The program could not start: {error}."),
            );
            ExitCode::FAILURE
        }
    }
}

fn start(autostart: bool) -> Result<(), StartError> {
    let Some(_guard) = SingleInstanceGuard::acquire(MUTEX).map_err(StartError::Instance)? else {
        if !autostart && let Err(error) = post_to(BACKGROUND_CLASS, AppMessage::ShowSettings) {
            tracing::warn!(error = %error, "the running copy could not be asked to show its settings");
        }
        return Ok(());
    };
    let files = AppFiles::under(&roaming_app_data().map_err(StartError::Folder)?);
    std::fs::create_dir_all(&files.folder).map_err(StartError::MakeFolder)?;
    install_log(&files);
    tracing::info!(version = env!("CARGO_PKG_VERSION"), autostart, "starting");
    import_old_program(&files);
    let exe = std::env::current_exe().map_err(StartError::Exe)?;
    let (commands, received) = mpsc::unbounded_channel();
    let engine = Engine::new(files.clone(), exe.clone());
    let engine_thread =
        platform_task::spawn_thread("engine", move || run_engine(&engine, received)).map_err(StartError::Engine)?;
    let shell = Rc::new(Shell {
        popup: PopupNotifier::new(exe.clone()),
        exe,
        files,
        commands,
        tray: RefCell::new(None),
    });
    let window = {
        let shell = Rc::clone(&shell);
        MessageWindow::new(BACKGROUND_CLASS, move |message| shell.on_message(message))
            .map_err(StartError::MessageWindow)?
    };
    shell.refresh_tray();
    if !autostart {
        shell.open_settings();
    }
    // Pages touched only while starting are handed back, so the memory held is what the program really uses.
    if let Err(error) = trim_working_set() {
        tracing::debug!(error = %error, "could not trim the working set");
    }
    window.run_loop();
    shell.send(Command::Quit);
    // The icon goes before the engine stops, so it is never left behind.
    drop(shell.tray.take());
    if let Err(error) = engine_thread.join() {
        tracing::error!(error = %error, "the engine thread ended badly");
    }
    tracing::info!("stopped");
    Ok(())
}

/// The engine's own runtime: one thread is enough, and it keeps the memory small.
fn run_engine(engine: &Engine, commands: mpsc::UnboundedReceiver<Command>) {
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(error = %error, "the engine's runtime could not start");
            return;
        }
    };
    let stop = root_token();
    runtime.block_on(engine.supervise(commands, &stop));
}

#[expect(clippy::disallowed_methods, reason = "the composition root makes the root token")]
fn root_token() -> CancellationToken {
    CancellationToken::new()
}

/// The log: plain text a person reads, beside the settings, started afresh each run.
fn install_log(files: &AppFiles) {
    let Ok(file) = File::create(&files.log) else { return };
    #[expect(clippy::disallowed_methods, reason = "the composition root installs the subscriber")]
    let installed = tracing_subscriber::fmt()
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .try_init();
    if installed.is_err() {
        // Another subscriber is already installed, as in a test; it keeps the log.
    }
}

/// On a first start, the settings and history of the program this one replaces, so a person sets nothing up twice
/// and gets no alert twice.
fn import_old_program(files: &AppFiles) {
    if files.settings.exists() {
        return;
    }
    let old = OldProgram::new(files.old_program.clone());
    match old.settings() {
        Ok(Some(settings)) => {
            if let Err(error) = SettingsFile::new(files.settings.clone()).save_now(&settings) {
                tracing::warn!(error = %error, "the old program's settings could not be kept");
            }
            tracing::info!("the old program's settings were taken over");
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(error = %error, "the old program's settings could not be read"),
    }
    match old.history() {
        Ok(Some(history)) => {
            let (file, _) = HistoryFile::open(files.history.clone());
            if let Err(error) = file.import(history.horizon, &history.sent) {
                tracing::warn!(error = %error, "the old program's history could not be kept");
            }
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(error = %error, "the old program's history could not be read"),
    }
    if old_program_starts_with_windows().unwrap_or(false) {
        tracing::warn!("the old program still starts with Windows, so a person may get every alert twice");
    }
}

/// An open settings window would otherwise stay after the program exits, showing a program that no longer runs.
fn close_settings_window() {
    match post_to(SETTINGS_CLASS, AppMessage::Quit) {
        Ok(()) | Err(PostError::NotRunning) => {}
        Err(error) => tracing::warn!(error = %error, "the settings window could not be closed"),
    }
}

/// What the message loop and the tray act on.
#[derive(Debug)]
struct Shell {
    exe: PathBuf,
    files: AppFiles,
    commands: UnboundedSender<Command>,
    popup: PopupNotifier,
    tray: RefCell<Option<Tray>>,
}

impl Shell {
    fn on_message(self: &Rc<Self>, message: AppMessage) {
        match message {
            AppMessage::Reload => {
                self.send(Command::Reload);
                self.refresh_tray();
            }
            AppMessage::ShowSettings => self.open_settings(),
            AppMessage::Quit => {
                self.send(Command::Quit);
                close_settings_window();
                end_message_loop();
            }
            AppMessage::Wake => {}
        }
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            tracing::debug!(?command, "the engine has already stopped");
        }
    }

    fn settings(&self) -> Settings {
        SettingsFile::new(self.files.settings.clone())
            .load_now()
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Shows or hides the tray icon as the settings say, in their language. While the icon's menu is open the tray
    /// is in use, and the change waits for the next reload.
    fn refresh_tray(self: &Rc<Self>) {
        let settings = self.settings();
        let Ok(mut tray) = self.tray.try_borrow_mut() else {
            return;
        };
        if !settings.tray_icon {
            *tray = None;
            return;
        }
        let tooltip = tray_tooltip(settings.language);
        if let Some(shown) = tray.as_ref() {
            if let Err(error) = shown.set_tooltip(tooltip) {
                tracing::debug!(error = %error, "the tray's tooltip could not be changed");
            }
            return;
        }
        let shell: Weak<Self> = Rc::downgrade(self);
        match Tray::add(TRAY_ICON, tooltip, move |event| {
            if let Some(shell) = shell.upgrade() {
                shell.on_tray(event);
            }
        }) {
            Ok(added) => *tray = Some(added),
            Err(error) => tracing::warn!(error = %error, "the tray icon could not be shown"),
        }
    }

    fn on_tray(&self, event: TrayEvent) {
        match event {
            TrayEvent::Click | TrayEvent::DoubleClick | TrayEvent::Activate => self.open_settings(),
            TrayEvent::MenuRequested => self.show_menu(),
        }
    }

    fn show_menu(&self) {
        let entries = tray_menu(self.settings().language);
        let items: Vec<MenuItem> = (1_u32..)
            .zip(&entries)
            .map(|(id, entry)| MenuItem::Command {
                id,
                label: entry.label.to_owned(),
                checked: None,
                enabled: true,
            })
            .collect();
        let chosen = match self
            .tray
            .try_borrow()
            .map(|tray| tray.as_ref().map(|tray| tray.show_menu(&items)))
        {
            Ok(Some(Ok(chosen))) => chosen,
            Ok(Some(Err(error))) => {
                tracing::warn!(error = %error, "the tray menu could not be shown");
                None
            }
            Ok(None) | Err(_) => None,
        };
        let Some(entry) = chosen.and_then(|id| entries.get(usize::try_from(id).ok()?.checked_sub(1)?)) else {
            return;
        };
        match entry.choice {
            TrayChoice::OpenSettings => self.open_settings(),
            TrayChoice::TestPopup => self.test_popup(),
            TrayChoice::Exit => {
                if let Err(error) = post_to(BACKGROUND_CLASS, AppMessage::Quit) {
                    tracing::error!(error = %error, "could not ask the program to exit");
                }
            }
        }
    }

    /// Starts the settings window; the window keeps itself to one.
    fn open_settings(&self) {
        match Process::new(&self.exe).arg(SETTINGS_ARG).spawn() {
            Ok(child) => leave_running(child, "settings"),
            Err(error) => tracing::error!(error = %error, "the settings window could not be opened"),
        }
    }

    fn test_popup(&self) {
        let text = "This is a test of the pop-up. It is not an alert.\nポップアップのテストです。警報ではありません。";
        if let Err(error) = self.popup.show("Japan Disaster Alerts: test", text) {
            tracing::warn!(error = %error, "the test pop-up could not be shown");
        }
    }
}
