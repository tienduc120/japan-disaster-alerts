use std::path::Path;

use super::{Install, Step, run_value, step};

#[test]
fn the_run_value_quotes_the_path_and_marks_the_start_as_by_windows() {
    let value = run_value(Path::new(
        r"C:\Program Files\Japan Disaster Alerts\japan-disaster-alerts.exe",
    ));

    assert_eq!(
        value,
        r#""C:\Program Files\Japan Disaster Alerts\japan-disaster-alerts.exe" autostart"#
    );
}

#[test]
fn a_loose_install_starts_through_the_run_key_and_a_store_install_through_its_package() {
    assert_eq!(
        [true, false].map(|on| step(Install::Loose, on)),
        [Step::SetRunValue, Step::DeleteRunValue]
    );
    assert_eq!(
        [true, false].map(|on| step(Install::Packaged, on)),
        [Step::EnablePackageStartup, Step::DisablePackageStartup]
    );
}

#[cfg(windows)]
#[test]
fn a_run_value_is_written_read_and_removed() {
    use super::system::{delete_run_value, read_run_value, set_run_value};
    let name = format!("JdaTest-{}", std::process::id());
    let exe = Path::new(r"C:\test\japan-disaster-alerts.exe");

    set_run_value(&name, exe).unwrap();
    let written = read_run_value(&name).unwrap();
    delete_run_value(&name).unwrap();
    let removed = read_run_value(&name).unwrap();
    delete_run_value(&name).unwrap();

    assert_eq!(written, Some(run_value(exe)));
    assert_eq!(removed, None, "and removing a missing value is fine");
}
