//! Small files written whole, so a crash never leaves half of one.

use std::io;
use std::path::Path;

/// The file's bytes, or `None` when there is no such file: a first run, not an error.
pub(crate) fn read_if_present(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// A byte-order mark is not JSON, and Windows editors add one without being asked.
pub(crate) fn without_bom(data: &[u8]) -> &[u8] {
    data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)
}

/// Writes the whole file to a sibling first and renames it over the old one, creating the folder when it is missing.
pub(crate) fn write_whole(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    std::fs::write(&temporary, data)?;
    std::fs::rename(&temporary, path)
}
