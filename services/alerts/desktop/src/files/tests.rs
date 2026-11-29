use std::path::Path;

use super::AppFiles;

#[test]
fn every_file_sits_in_the_programs_own_folder_and_the_old_one_beside_it() {
    let files = AppFiles::under(Path::new(r"C:\Users\a\AppData\Roaming"));

    assert_eq!(
        files.folder,
        Path::new(r"C:\Users\a\AppData\Roaming").join("japan-disaster-alerts")
    );
    assert_eq!(files.settings, files.folder.join("settings.json"));
    assert_eq!(files.history, files.folder.join("history.json"));
    assert_eq!(files.status, files.folder.join("status.json"));
    assert_eq!(files.log, files.folder.join("log.txt"));
    assert_eq!(files.window, files.folder.join("window.json"));
    assert_eq!(
        files.old_program,
        Path::new(r"C:\Users\a\AppData\Roaming").join("japan-emergency-alerts")
    );
}
