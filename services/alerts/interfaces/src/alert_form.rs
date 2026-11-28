use alerts_application::{AlertRepository, CreateAlert, CreateAlertCommand, CreateAlertError, CreateAlertResult};
use platform_clock::Clock;

/// The form a window draws to create a alert: what the user typed, and the message shown under it after a submit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlertForm {
    pub id: String,
    pub name: String,
    pub message: Option<Message>,
}

/// What the window tells the user after an action; a problem is drawn as an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Done(String),
    Problem(String),
}

impl AlertForm {
    /// Runs the use case on what the user typed and keeps the message to show.
    pub async fn submit<R: AlertRepository, C: Clock>(&mut self, create: &CreateAlert<R, C>) {
        let outcome = create
            .execute(CreateAlertCommand {
                id: self.id.clone(),
                name: self.name.clone(),
            })
            .await;
        self.message = Some(message(outcome));
    }
}

/// Exhaustive on purpose: a new outcome does not compile until someone decides what the user sees.
fn message(outcome: Result<CreateAlertResult, CreateAlertError>) -> Message {
    match outcome {
        Ok(created) => Message::Done(format!("created {}", created.id)),
        Err(e @ (CreateAlertError::Invalid(_) | CreateAlertError::AlreadyExists(_))) => Message::Problem(e.to_string()),
        Err(e @ CreateAlertError::Storage(_)) => {
            tracing::error!(error = ?e, "create alert");
            Message::Problem("could not save; try again".to_owned())
        }
    }
}

#[cfg(test)]
mod tests;
