use alerts_domain::{Alert, AlertError, AlertId};
use platform_clock::Clock;

use crate::{AlertRepository, SaveError};

/// Plain values in, so a caller never builds a domain type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateAlertCommand {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateAlertResult {
    pub id: String,
}

/// Every outcome a caller can branch on; `interfaces` maps each one to a status.
#[derive(Debug, thiserror::Error)]
pub enum CreateAlertError {
    #[error("invalid command: {0}")]
    Invalid(#[from] AlertError),
    #[error("{0} already exists")]
    AlreadyExists(String),
    #[error("could not save")]
    Storage(#[source] SaveError),
}

#[derive(Debug)]
pub struct CreateAlert<R, C> {
    repo: R,
    clock: C,
}

impl<R: AlertRepository, C: Clock> CreateAlert<R, C> {
    pub const fn new(repo: R, clock: C) -> Self {
        Self { repo, clock }
    }

    /// The caller chooses the id, so a retried request meets `AlreadyExists` instead of creating a second copy.
    pub async fn execute(&self, cmd: CreateAlertCommand) -> Result<CreateAlertResult, CreateAlertError> {
        let alert = Alert::new(AlertId::new(&cmd.id)?, &cmd.name, self.clock.now())?;
        let id = alert.id().as_str().to_owned();
        match self.repo.save(&alert).await {
            Ok(()) => Ok(CreateAlertResult { id }),
            Err(SaveError::AlreadyExists) => Err(CreateAlertError::AlreadyExists(id)),
            Err(e @ SaveError::Storage(_)) => Err(CreateAlertError::Storage(e)),
        }
    }

    #[cfg(test)]
    const fn repository(&self) -> &R {
        &self.repo
    }
}

#[cfg(test)]
mod tests;
