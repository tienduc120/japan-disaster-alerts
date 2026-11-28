use alerts_domain::{Intensity, Location};
use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone};

use crate::NotifyError;

/// Posts the heartbeat, a status message on the webhook. It is how a silent death is noticed: the message stops.
pub trait StatusSender: Send + Sync {
    fn send_status(&self, text: &str) -> impl Future<Output = Result<(), NotifyError>> + Send;
}

/// What the heartbeat says: since when the program watches, what, how many alerts it sent, and how each source is
/// doing, so a program that is running but blind says so.
#[derive(Debug)]
pub struct StatusReport<'a> {
    pub started: Timestamp,
    pub location: Location,
    pub threshold: Intensity,
    pub sent: u64,
    pub sources: &'a [String],
}

pub fn status_text(report: &StatusReport<'_>) -> String {
    let mut lines = vec![
        format!("Japan Disaster Alerts is running (since {}).", in_jst(report.started)),
        format!(
            "Watching: {} (earthquake reports from {}).",
            report.location,
            report.threshold.japanese()
        ),
        format!("Alerts sent since then: {}.", report.sent),
    ];
    lines.extend(report.sources.iter().cloned());
    lines.push("This is a status message, not an alert.".to_owned());
    lines.join("\n")
}

/// Japan has no daylight saving time, so Japan Standard Time is a fixed nine hours ahead.
fn in_jst(at: Timestamp) -> String {
    let jst = TimeZone::fixed(Offset::constant(9));
    format!("{} JST", at.to_zoned(jst).strftime("%Y-%m-%d %H:%M"))
}

#[cfg(test)]
mod tests;
