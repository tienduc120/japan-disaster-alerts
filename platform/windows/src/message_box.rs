//! A message box: the pop-up that tells a person of an alert on this PC. Showing one waits until it is closed, so the
//! program shows it from a helper process, never from an alert source.

use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_SYSTEMMODAL, MB_TOPMOST, MessageBoxW,
};
use windows::core::HSTRING;

/// Shows a top-most message box with `title` and `text` on this thread and returns once the person closes it.
pub fn show_message_box(title: &str, text: &str) {
    // SAFETY: both strings are terminated and outlive the call, and no owner window is given, so the box is a
    // top-level window of this thread.
    let closed = unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_OK | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND | MB_SYSTEMMODAL,
        )
    };
    tracing::debug!(button = closed.0, "the message box was closed");
}
