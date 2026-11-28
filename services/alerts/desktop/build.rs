//! Writes the icons, the version information and the manifest into the Windows executable. Icon 1 is the
//! executable's own; the tray shows icon 2.

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    // Paths from the manifest folder, fixed when this script is built, so the resource compiler finds them from any
    // folder it runs in.
    winresource::WindowsResource::new()
        .set_icon(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../icon/app.ico"))
        .set_icon_with_id(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../icon/app.ico"), "2")
        .set("ProductName", "Japan Disaster Alerts")
        .set("FileDescription", "Japan Disaster Alerts")
        .set("OriginalFilename", "japan-disaster-alerts.exe")
        .set("LegalCopyright", "MIT")
        .set_manifest_file(concat!(env!("CARGO_MANIFEST_DIR"), "/japan-disaster-alerts.manifest"))
        .compile()
}

/// Only a Windows executable carries these resources.
#[cfg(not(windows))]
fn main() {}
