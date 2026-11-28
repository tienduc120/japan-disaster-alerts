use std::error::Error;

use alerts_domain::Alert;

/// A port: the application declares what it needs; infrastructure implements it. The future is `Send` so a use case
/// can run on any runtime thread.
pub trait AlertRepository: Send + Sync {
    /// Saves a new value. A taken id is [`SaveError::AlreadyExists`], whatever the storage.
    fn save(&self, alert: &Alert) -> impl Future<Output = Result<(), SaveError>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("this id is taken")]
    AlreadyExists,
    #[error("storage failed")]
    Storage(#[source] Box<dyn Error + Send + Sync>),
}
