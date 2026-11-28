use std::path::PathBuf;

use alerts_application::Settings;
use alerts_infrastructure::{SettingsFile, StatusFile};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{Command, Engine};
use crate::AppFiles;

/// A folder of its own for the test, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let test: String = std::thread::current()
            .name()
            .unwrap_or("test")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let path = std::env::temp_dir().join(format!("jda-desktop-{}-{test}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            tracing::debug!(error = %error, "test folder not removed");
        }
    }
}

#[expect(clippy::disallowed_methods, reason = "a test is its own composition root")]
fn root_token() -> CancellationToken {
    CancellationToken::new()
}

#[tokio::test]
async fn with_settings_to_fix_the_engine_says_it_does_not_watch_and_quits_when_told() {
    let folder = Folder::new();
    let files = AppFiles::under(&folder.0);
    // Neither a webhook nor the pop-up: nobody could be told, so nothing is watched.
    let nobody = Settings {
        popup: false,
        ..Settings::default()
    };
    SettingsFile::new(files.settings.clone()).save_now(&nobody).unwrap();
    let engine = Engine::new(files.clone(), PathBuf::from("unused.exe"));
    let (commands, received) = mpsc::unbounded_channel();
    let stop = root_token();
    let status = StatusFile::new(files.status.clone());
    let driver = async {
        let shown = written(&status).await;
        commands.send(Command::Quit).unwrap();
        shown
    };

    let ((), shown) = tokio::join!(engine.supervise(received, &stop), driver);

    let shown = shown.expect("the status was written");
    assert!(!shown.watching, "nothing is watched until the settings are fixed");
    assert_eq!(shown.sources, Vec::new());
}

#[tokio::test]
async fn a_reload_reads_the_settings_again() {
    let folder = Folder::new();
    let files = AppFiles::under(&folder.0);
    let engine = Engine::new(files.clone(), PathBuf::from("unused.exe"));
    let nobody = Settings {
        popup: false,
        ..Settings::default()
    };
    SettingsFile::new(files.settings.clone()).save_now(&nobody).unwrap();
    let (commands, received) = mpsc::unbounded_channel();
    let stop = root_token();
    let status = StatusFile::new(files.status.clone());
    let driver = async {
        written(&status).await;
        std::fs::remove_file(&files.status).unwrap();
        commands.send(Command::Reload).unwrap();
        written(&status).await;
        commands.send(Command::Quit).unwrap();
    };

    let finished = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(engine.supervise(received, &stop), driver)
    })
    .await;

    assert!(
        finished.is_ok(),
        "the reload ran the settings again and wrote the status anew, then quit"
    );
}

/// Waits until the engine has written a status, for at most a few seconds.
async fn written(status: &StatusFile) -> Option<alerts_application::Snapshot> {
    for _ in 0..300 {
        if let Some(snapshot) = status.read().unwrap() {
            return Some(snapshot);
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    None
}
