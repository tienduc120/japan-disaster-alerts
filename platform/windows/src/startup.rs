//! Starting the app with Windows: a value under the user's `Run` key for a loose install, or the package's startup task
//! for a Store install. The value starts the program with the autostart marker, so a start by Windows shows nothing.

use std::path::Path;

#[cfg(any(windows, test))]
use crate::package::Install;

/// The argument that marks a start by Windows.
pub const AUTOSTART_ARG: &str = "autostart";

/// The name of the `Run` value.
#[cfg(windows)]
const ENTRY_NAME: &str = "Japan Disaster Alerts";
/// The `Run` value of the program this one replaces, japan-emergency-alerts.
#[cfg(windows)]
const OLD_ENTRY_NAME: &str = "Japan Emergency Alerts";

/// The program as the `Run` value names it: the path in quotes, so spaces do not split it, then the marker.
#[must_use]
pub fn run_value(exe: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

/// The one change that turns starting with Windows on or off for an install.
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    SetRunValue,
    DeleteRunValue,
    EnablePackageStartup,
    DisablePackageStartup,
}

#[cfg(any(windows, test))]
const fn step(install: Install, on: bool) -> Step {
    match (install, on) {
        (Install::Loose, true) => Step::SetRunValue,
        (Install::Loose, false) => Step::DeleteRunValue,
        (Install::Packaged, true) => Step::EnablePackageStartup,
        (Install::Packaged, false) => Step::DisablePackageStartup,
    }
}

#[cfg(windows)]
pub use self::system::{StartupError, old_program_starts_with_windows, set_start_with_windows, starts_with_windows};

#[cfg(windows)]
mod system {
    use std::path::Path;

    use windows::ApplicationModel::StartupTaskState;
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ,
        RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    use super::{ENTRY_NAME, OLD_ENTRY_NAME, Step, run_value, step};
    use crate::package::{Install, ProgramPathError, program_path};
    use crate::package_startup;

    /// Why starting with Windows could not be changed or read.
    #[derive(Debug, thiserror::Error)]
    pub enum StartupError {
        #[error("could not find the path that starts the program")]
        ProgramPath(#[source] ProgramPathError),
        #[error("could not {action} the startup entry in the registry")]
        Registry {
            action: &'static str,
            #[source]
            source: windows::core::Error,
        },
        #[error("could not {action} the package's startup task")]
        PackageStartup {
            action: &'static str,
            #[source]
            source: windows::core::Error,
        },
        /// The user turned the app off among the startup apps in Task Manager, which only they can undo.
        #[error("the app is turned off among the startup apps in Task Manager")]
        DisabledByUser,
        /// Windows left the package's startup task off, as a policy or another setting has it.
        #[error("windows left the package's startup task off, in state {0}")]
        PackageStartupOff(i32),
    }

    /// Turns starting with Windows on or off.
    pub fn set_start_with_windows(on: bool) -> Result<(), StartupError> {
        match step(Install::current(), on) {
            Step::SetRunValue => set_run_value(ENTRY_NAME, &program_path().map_err(StartupError::ProgramPath)?),
            Step::DeleteRunValue => delete_run_value(ENTRY_NAME),
            Step::EnablePackageStartup => {
                let state = package_startup::enable().map_err(|source| package_error("turn on", source))?;
                enable_outcome(state)
            }
            Step::DisablePackageStartup => {
                package_startup::disable().map_err(|source| package_error("turn off", source))
            }
        }
    }

    /// Whether the app starts with Windows now.
    pub fn starts_with_windows() -> Result<bool, StartupError> {
        match Install::current() {
            Install::Loose => Ok(read_run_value(ENTRY_NAME)?.is_some()),
            Install::Packaged => {
                let state = package_startup::state().map_err(|source| package_error("read", source))?;
                Ok(matches!(
                    state,
                    StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
                ))
            }
        }
    }

    /// Whether the program this one replaces still starts with Windows, so a person would get every alert twice.
    pub fn old_program_starts_with_windows() -> Result<bool, StartupError> {
        Ok(read_run_value(OLD_ENTRY_NAME)?.is_some())
    }

    fn package_error(action: &'static str, source: windows::core::Error) -> StartupError {
        StartupError::PackageStartup { action, source }
    }

    /// What the state of the package's startup task, after asking to turn it on, means.
    const fn enable_outcome(state: StartupTaskState) -> Result<(), StartupError> {
        match state {
            StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Ok(()),
            StartupTaskState::DisabledByUser => Err(StartupError::DisabledByUser),
            other => Err(StartupError::PackageStartupOff(other.0)),
        }
    }

    const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

    /// An open registry key, closed on drop.
    struct Key(HKEY);

    impl Key {
        /// The `Run` key, created when it is missing.
        fn create_run() -> Result<Self, StartupError> {
            let mut key = HKEY::default();
            // SAFETY: the key name is a terminated string that outlives the call, `key` is a local the call fills, and
            // the optional arguments are null or plain flags.
            let result = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    None,
                    PCWSTR::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    None,
                    &raw mut key,
                    None,
                )
            };
            result.ok().map_err(|source| registry_error("open", source))?;
            Ok(Self(key))
        }

        /// The `Run` key opened for `access`, or `None` when it does not exist.
        fn open_run(access: REG_SAM_FLAGS) -> Result<Option<Self>, StartupError> {
            let mut key = HKEY::default();
            // SAFETY: the key name is a terminated string that outlives the call, and `key` is a local the call fills.
            let result = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, access, &raw mut key) };
            if result == ERROR_FILE_NOT_FOUND {
                return Ok(None);
            }
            result.ok().map_err(|source| registry_error("open", source))?;
            Ok(Some(Self(key)))
        }
    }

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful open and is closed once, here.
            let closed = unsafe { RegCloseKey(self.0) };
            if let Err(error) = closed.ok() {
                tracing::warn!(error = ?error, "could not close a registry key");
            }
        }
    }

    fn registry_error(action: &'static str, source: windows::core::Error) -> StartupError {
        StartupError::Registry { action, source }
    }

    /// Writes the `Run` value `name`, pointing at `exe`.
    pub(super) fn set_run_value(name: &str, exe: &Path) -> Result<(), StartupError> {
        let key = Key::create_run()?;
        let data: Vec<u8> = run_value(exe)
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        // SAFETY: the key is open for writing, the name is a terminated string, and the data is a terminated UTF-16
        // string as `REG_SZ` requires; both outlive the call.
        let result = unsafe { RegSetValueExW(key.0, &HSTRING::from(name), None, REG_SZ, Some(&data)) };
        result.ok().map_err(|source| registry_error("write", source))
    }

    /// Deletes the `Run` value `name`; a value that is not there is already as wanted.
    pub(super) fn delete_run_value(name: &str) -> Result<(), StartupError> {
        let Some(key) = Key::open_run(KEY_SET_VALUE)? else {
            return Ok(());
        };
        // SAFETY: the key is open for writing and the name is a terminated string that outlives the call.
        let result = unsafe { RegDeleteValueW(key.0, &HSTRING::from(name)) };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        result.ok().map_err(|source| registry_error("delete", source))
    }

    /// The text of the `Run` value `name`, or `None` when it is not there.
    pub(super) fn read_run_value(name: &str) -> Result<Option<String>, StartupError> {
        let Some(key) = Key::open_run(KEY_QUERY_VALUE)? else {
            return Ok(None);
        };
        let mut buffer = [0_u16; 1024];
        let mut bytes = u32::try_from(size_of_val(&buffer)).unwrap_or(0);
        // SAFETY: the key is open for reading, the name is a terminated string, and the buffer is `bytes` long.
        let result = unsafe {
            RegGetValueW(
                key.0,
                PCWSTR::null(),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&raw mut bytes),
            )
        };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        result.ok().map_err(|source| registry_error("read", source))?;
        let units = usize::try_from(bytes).unwrap_or(0) / 2;
        let text = buffer.get(..units).unwrap_or_default();
        Ok(Some(String::from_utf16_lossy(text).trim_end_matches('\0').to_owned()))
    }
}

#[cfg(test)]
mod tests;
