use super::{Mode, mode};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

#[test]
fn a_double_click_starts_the_background_and_shows_the_settings() {
    assert_eq!(mode(&args(&[])), Mode::Background { autostart: false });
}

#[test]
fn a_start_by_windows_is_marked() {
    assert_eq!(mode(&args(&["autostart"])), Mode::Background { autostart: true });
}

#[test]
fn the_window_and_the_popup_are_processes_of_their_own() {
    assert_eq!(mode(&args(&["settings"])), Mode::Settings);
    assert_eq!(mode(&args(&["popup-window"])), Mode::Popup);
}

#[test]
fn an_argument_this_version_does_not_know_starts_the_background() {
    assert_eq!(
        mode(&args(&["--from-a-newer-version"])),
        Mode::Background { autostart: false }
    );
}

#[cfg(windows)]
#[test]
fn the_autostart_marker_is_the_one_the_run_value_writes() {
    assert_eq!(super::AUTOSTART_ARG, platform_windows::AUTOSTART_ARG);
}
