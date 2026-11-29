use platform_windows::AppMessage;

use super::{WindowRequest, request_for};

#[test]
fn the_background_exiting_closes_the_window() {
    assert_eq!(request_for(AppMessage::Quit), Some(WindowRequest::Close));
}

#[test]
fn a_second_launch_brings_the_open_window_to_the_front() {
    assert_eq!(request_for(AppMessage::ShowSettings), Some(WindowRequest::Front));
}

#[test]
fn messages_for_the_background_leave_the_window_alone() {
    for message in [AppMessage::Reload, AppMessage::Wake] {
        assert_eq!(request_for(message), None, "{message:?}");
    }
}
