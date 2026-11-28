//! The pop-up: a message box shown by a helper process, so showing it, which waits until it is closed, never holds up
//! the program. The helper gets the title and text on standard input.

use std::future::ready;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use alerts_application::{Notifier, NotifyError};
use alerts_domain::Alert;
use alerts_infrastructure::popup_message;

use crate::POPUP_ARG;

const CHANNEL: &str = "pop-up";

/// What the helper reads: the title on the first line, the text after it.
pub fn encode_popup(title: &str, text: &str) -> String {
    format!("{title}\n{text}")
}

/// The title and the text the helper shows.
pub fn decode_popup(input: &str) -> (&str, &str) {
    input.split_once('\n').unwrap_or((input, ""))
}

/// Tells a person on this PC by starting the helper and leaving it be.
#[derive(Debug, Clone)]
pub struct PopupNotifier {
    exe: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum PopupError {
    #[error("the pop-up could not be started")]
    Start(#[source] std::io::Error),
    #[error("the pop-up could not be told what to show")]
    Write(#[source] std::io::Error),
}

impl PopupNotifier {
    /// `exe` is this program, which the helper is a launch of.
    pub const fn new(exe: PathBuf) -> Self {
        Self { exe }
    }

    /// Starts a helper that shows `title` and `text`, and returns at once.
    pub fn show(&self, title: &str, text: &str) -> Result<(), PopupError> {
        let mut child = Command::new(&self.exe)
            .arg(POPUP_ARG)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(PopupError::Start)?;
        let written = child.stdin.take().map_or(Ok(()), |mut stdin| {
            stdin.write_all(encode_popup(title, text).as_bytes())
        });
        leave_running(child, "pop-up");
        written.map_err(PopupError::Write)
    }
}

/// A helper lives until the person closes it; a thread of its own waits for it, so the caller never does.
pub(crate) fn leave_running(mut child: Child, name: &'static str) {
    let waited = platform_task::spawn_thread(name, move || {
        if let Err(error) = child.wait() {
            tracing::debug!(name, error = %error, "a helper process could not be waited for");
        }
    });
    if let Err(error) = waited {
        tracing::debug!(name, error = %error, "no thread waits for a helper process");
    }
}

impl Notifier for PopupNotifier {
    fn notify(&self, alert: &Alert) -> impl Future<Output = Result<(), NotifyError>> + Send {
        let (title, text) = popup_message(alert);
        ready(
            self.show(&title, &text)
                .map_err(|error| NotifyError::new(CHANNEL, error)),
        )
    }
}

#[cfg(test)]
mod tests;
