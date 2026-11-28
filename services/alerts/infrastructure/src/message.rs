//! What a webhook receives: a Discord message, or one structured JSON object for anything else. JMA's text is always
//! relayed unchanged, with the source named and the relay said to be unofficial.

use alerts_domain::{Alert, AlertKind, Intensity};
use jiff::tz::{Offset, TimeZone};
use serde_json::{Map, Value, json};

pub(crate) const SOURCE: &str = "Japan Meteorological Agency";
/// The disclaimer the JMA terms and plain honesty ask for: the text is JMA's, the wrapping is ours.
pub(crate) const NOTICE: &str =
    "Unofficial relay by Japan Disaster Alerts, not affiliated with JMA. Do not rely on it alone.";
/// Says it is not an alert, so nobody in the channel mistakes it for one.
pub(crate) const TEST_TEXT: &str =
    "Test message from Japan Disaster Alerts. If you can read this, your webhook works. This is not an alert.";

/// Discord's cap on the characters of one message.
pub(crate) const DISCORD_LIMIT: usize = 2000;

/// What the receiver expects in the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookFormat {
    /// `{"content": "..."}`, split to fit Discord's message size.
    Discord,
    /// One structured JSON object per alert.
    Json,
}

impl WebhookFormat {
    /// Discord for Discord's own hosts, plain JSON for everything else. The host must match exactly or be a
    /// subdomain, so `notdiscord.com` and `discord.com.example` do not count.
    pub fn for_host(host: &str) -> Self {
        let host = host.to_ascii_lowercase();
        let discord = ["discord.com", "discordapp.com"]
            .into_iter()
            .any(|domain| host == domain || host.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.')));
        if discord { Self::Discord } else { Self::Json }
    }
}

/// The message a person reads: a heading, JMA's text exactly as received, and the credit.
pub(crate) fn render(alert: &Alert) -> String {
    // No reason is given for lateness: it can follow a retry or a delay at JMA as well as time spent offline.
    let late = if alert.is_late() { " | sent late" } else { "" };
    format!(
        "**{}** | {} JST{late}\n{}\n\nSource: {SOURCE}. {NOTICE}",
        alert.kind().label(),
        in_jst(alert),
        alert.text()
    )
}

/// The pop-up's title and body: plain text, since a message box shows no markdown.
pub fn popup_message(alert: &Alert) -> (String, String) {
    let late = if alert.is_late() { " (sent late)" } else { "" };
    let title = format!("Japan Disaster Alerts: {}", alert.kind().label());
    let body = format!(
        "{} JST{late}\n\n{}\n\nSource: {SOURCE}. {NOTICE}",
        in_jst(alert),
        alert.text()
    );
    (title, body)
}

/// When JMA issued the alert, in Japan time. A fixed zone, so the time is right on a machine without time zone data;
/// Japan has no daylight saving time.
fn in_jst(alert: &Alert) -> String {
    let jst = TimeZone::fixed(Offset::constant(9));
    alert.issued().to_zoned(jst).strftime("%Y-%m-%d %H:%M").to_string()
}

/// One Discord body per part of the message. No mention in the text can ping anyone.
pub(crate) fn discord_bodies(message: &str) -> Vec<String> {
    split(message, DISCORD_LIMIT)
        .into_iter()
        .map(|part| json!({"content": part, "allowed_mentions": {"parse": []}}).to_string())
        .collect()
}

/// The structured body for a receiver that is not Discord.
pub(crate) fn alert_json(alert: &Alert) -> String {
    let areas: Vec<Value> = alert
        .areas()
        .iter()
        .map(|area| {
            let prefecture = area.prefecture().code();
            // Only an earthquake report measures shaking; a level on any other alert would read as "no shaking".
            if alert.kind() == AlertKind::EarthquakeReport {
                let level = area.intensity().unwrap_or(Intensity::Zero);
                json!({"prefecture": prefecture, "intensity": level.as_str()})
            } else {
                json!({"prefecture": prefecture})
            }
        })
        .collect();
    let mut body = json!({
        "id": alert.id().as_str(),
        "kind": alert.kind().slug(),
        "issued": alert.issued().to_string(),
        "areas": areas,
        "text": alert.text(),
        "source": SOURCE,
        "notice": NOTICE,
        "message": render(alert),
    });
    if let (true, Some(fields)) = (alert.is_late(), body.as_object_mut()) {
        fields.insert("late".to_owned(), Value::Bool(true));
    }
    body.to_string()
}

/// The program's own words, such as the heartbeat or a test; `key` says which kind of notice it is.
pub(crate) fn notice_json(key: &str, text: &str) -> String {
    let mut body = Map::new();
    body.insert(key.to_owned(), Value::Bool(true));
    body.insert("message".to_owned(), Value::String(text.to_owned()));
    Value::Object(body).to_string()
}

/// Cuts a message into parts of at most `limit` characters, only at line breaks, so joining the parts with a line
/// break gives back the original. A single line longer than the limit is cut at the limit.
pub(crate) fn split(message: &str, limit: usize) -> Vec<String> {
    if message.chars().count() <= limit {
        return vec![message.to_owned()];
    }
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut used = 0;
    // A part can start with a blank line, so whether it has started is not whether it is empty.
    let mut started = false;
    for line in message.split('\n') {
        for piece in chop(line, limit) {
            let length = piece.chars().count();
            if started && used + 1 + length > limit {
                parts.push(std::mem::take(&mut current));
                (used, started) = (0, false);
            }
            if started {
                current.push('\n');
                used += 1;
            }
            current.push_str(&piece);
            used += length;
            started = true;
        }
    }
    parts.push(current);
    parts
}

/// A line in pieces of at most `limit` characters.
fn chop(line: &str, limit: usize) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars.chunks(limit).map(|chunk| chunk.iter().collect()).collect()
}

#[cfg(test)]
mod tests;
