//! This service's use cases, and the ports their adapters implement (ADR-0007). A use case takes a command of plain
//! values and returns its own result and error types, so delivery never handles a domain type.

mod activity;
mod appearance;
mod channels;
mod choices;
mod heartbeat;
mod ports;
mod relay;
mod settings;
mod snapshot;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use activity::{Activity, ActivityLog, MAX_ACTIVITY, Outcome};
pub use appearance::Theme;
pub use channels::{Channels, DeliveryError};
pub use choices::{PrefectureChoice, RegionChoice, StrengthChoice, region_choices, strength_choices};
pub use heartbeat::{StatusReport, StatusSender, status_text};
pub use ports::{AlertSink, Health, History, HistoryError, Notifier, NotifyError};
pub use relay::{Relay, RelayError};
pub use settings::{
    Language, Loaded, MAX_HEARTBEAT_HOURS, SaveSettingsError, Settings, SettingsKeeper, SettingsProblem, SettingsStore,
    SettingsStoreError, Watch, Webhook,
};
pub use snapshot::{Snapshot, SourceLine};
