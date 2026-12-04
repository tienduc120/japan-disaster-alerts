use super::started_by_startup_task;

#[test]
fn a_process_outside_a_package_was_not_started_by_the_startup_task() {
    assert!(!started_by_startup_task());
}
