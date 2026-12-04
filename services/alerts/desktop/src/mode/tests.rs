use super::{Mode, mode};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

const fn by_a_person() -> bool {
    false
}

const fn by_the_startup_task() -> bool {
    true
}

#[test]
fn a_double_click_starts_the_background_and_shows_the_settings() {
    assert_eq!(mode(&args(&[]), by_a_person), Mode::Background { autostart: false });
}

#[test]
fn a_start_by_windows_is_marked() {
    assert_eq!(
        mode(&args(&["autostart"]), by_a_person),
        Mode::Background { autostart: true }
    );
}

#[test]
fn a_start_by_the_store_package_startup_task_shows_nothing() {
    assert_eq!(
        mode(&args(&[]), by_the_startup_task),
        Mode::Background { autostart: true }
    );
}

#[test]
fn the_window_and_the_popup_never_ask_how_the_process_started() {
    let unasked = || panic!("asked how a window or pop-up process started");
    assert_eq!(mode(&args(&["settings"]), unasked), Mode::Settings);
    assert_eq!(mode(&args(&["popup-window"]), unasked), Mode::Popup);
}

#[test]
fn an_argument_this_version_does_not_know_starts_the_background() {
    assert_eq!(
        mode(&args(&["--from-a-newer-version"]), by_a_person),
        Mode::Background { autostart: false }
    );
}

#[cfg(windows)]
#[test]
fn the_autostart_marker_is_the_one_the_run_value_writes() {
    assert_eq!(super::AUTOSTART_ARG, platform_windows::AUTOSTART_ARG);
}
