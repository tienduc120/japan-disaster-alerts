use alerts_domain::{Alert, AlertId, AlertKind, Area, Intensity, Prefecture};
use serde_json::{Value, json};

use super::{
    DISCORD_LIMIT, NOTICE, WebhookFormat, alert_json, discord_bodies, notice_json, popup_message, render, split,
};

fn prefecture(code: u8) -> Prefecture {
    Prefecture::from_code(code).unwrap()
}

fn alert(kind: AlertKind, areas: Vec<Area>, text: &str, late: bool) -> Alert {
    let issued = "2026-10-18T03:05:00Z".parse().unwrap();
    Alert::new(
        AlertId::new("eq-1").unwrap(),
        kind,
        issued,
        areas,
        text.to_owned(),
        late,
    )
    .unwrap()
}

fn parsed(body: &str) -> Value {
    serde_json::from_str(body).unwrap()
}

#[test]
fn the_message_is_a_heading_jma_text_unchanged_and_the_credit() {
    let message = render(&alert(
        AlertKind::Tsunami,
        vec![],
        "津波警報を発表しました。\n  東京湾内湾",
        false,
    ));

    assert_eq!(
        message,
        format!(
            "**Tsunami warning** | 2026-10-18 12:05 JST\n津波警報を発表しました。\n  東京湾内湾\n\nSource: Japan Meteorological Agency. {NOTICE}"
        )
    );
}

#[test]
fn a_late_alert_says_so_in_both_formats() {
    let late = alert(AlertKind::EarthquakeReport, vec![], "震源", true);

    assert!(render(&late).starts_with("**Earthquake report** | 2026-10-18 12:05 JST | sent late\n"));
    assert_eq!(parsed(&alert_json(&late))["late"], json!(true));
    assert_eq!(
        parsed(&alert_json(&alert(AlertKind::Tsunami, vec![], "x", false))).get("late"),
        None
    );
}

#[test]
fn a_discord_body_carries_the_text_and_mentions_cannot_ping_anyone() {
    let bodies = discord_bodies("@everyone 地震");

    assert_eq!(bodies.len(), 1);
    assert_eq!(
        parsed(&bodies[0]),
        json!({"content": "@everyone 地震", "allowed_mentions": {"parse": []}})
    );
}

#[test]
fn the_generic_webhook_gets_structured_json() {
    let body = alert_json(&alert(
        AlertKind::Tsunami,
        vec![Area::new(prefecture(13))],
        "津波警報",
        false,
    ));

    let value = parsed(&body);

    assert_eq!(value["id"], json!("eq-1"));
    assert_eq!(value["kind"], json!("tsunami"));
    assert_eq!(value["issued"], json!("2026-10-18T03:05:00Z"));
    assert_eq!(
        value["areas"],
        json!([{"prefecture": 13}]),
        "no intensity on an alert that measures none"
    );
    assert_eq!(value["text"], json!("津波警報"));
    assert_eq!(value["source"], json!("Japan Meteorological Agency"));
    assert_eq!(value["notice"], json!(NOTICE));
    assert!(value["message"].as_str().unwrap().contains("津波警報"));
}

#[test]
fn an_earthquake_report_carries_its_intensity_per_area() {
    let areas = vec![
        Area::with_intensity(prefecture(13), Intensity::FiveLower),
        Area::new(prefecture(14)),
    ];

    let value = parsed(&alert_json(&alert(AlertKind::EarthquakeReport, areas, "震度", false)));

    assert_eq!(
        value["areas"],
        json!([{"prefecture": 13, "intensity": "5-"}, {"prefecture": 14, "intensity": "0"}])
    );
}

#[test]
fn discord_is_picked_by_its_own_hosts_only() {
    for host in [
        "discord.com",
        "DISCORD.COM",
        "ptb.discord.com",
        "discordapp.com",
        "canary.discordapp.com",
    ] {
        assert_eq!(WebhookFormat::for_host(host), WebhookFormat::Discord, "{host}");
    }
    for host in ["notdiscord.com", "discord.com.example", "example.com", "discord"] {
        assert_eq!(WebhookFormat::for_host(host), WebhookFormat::Json, "{host}");
    }
}

#[test]
fn a_long_message_is_split_at_line_breaks_with_nothing_lost() {
    let line = "あ".repeat(300);
    let message = vec![line.as_str(); 20].join("\n");

    let parts = split(&message, DISCORD_LIMIT);

    assert!(parts.len() > 1);
    assert!(parts.iter().all(|part| part.chars().count() <= DISCORD_LIMIT));
    assert!(
        parts.iter().all(|part| part.split('\n').all(|l| l == line)),
        "never cut inside a line"
    );
    assert_eq!(parts.join("\n"), message);
}

#[test]
fn one_enormous_line_still_arrives_in_full_and_in_order() {
    let message: String = (0..4500)
        .map(|i| char::from(b'a' + u8::try_from(i % 26).unwrap()))
        .collect();

    let parts = split(&message, DISCORD_LIMIT);

    assert_eq!(
        parts.iter().map(|p| p.chars().count()).collect::<Vec<_>>(),
        [2000, 2000, 500]
    );
    assert_eq!(parts.concat(), message);
}

#[test]
fn a_short_message_is_one_part() {
    assert_eq!(split("short", DISCORD_LIMIT), ["short"]);
}

#[test]
fn a_notice_is_posted_as_it_is_with_its_kind() {
    assert_eq!(
        parsed(&notice_json("status", "running")),
        json!({"status": true, "message": "running"})
    );
}

#[test]
fn blank_lines_survive_the_split() {
    let block = "い".repeat(999);
    let message = format!("{block}\n{block}\n\n\n{block}\n\n{block}");

    let parts = split(&message, DISCORD_LIMIT);

    assert!(parts.len() > 1);
    assert!(parts.iter().all(|part| part.chars().count() <= DISCORD_LIMIT));
    assert_eq!(parts.join("\n"), message, "no blank line is lost at a part boundary");
}

#[test]
fn a_popup_has_the_kind_as_its_title_and_jma_text_with_the_credit_as_its_body() {
    let late = alert(AlertKind::Tsunami, vec![], "津波警報を発表しました。", true);

    let (title, body) = popup_message(&late);

    assert_eq!(title, "Japan Disaster Alerts: Tsunami warning");
    assert_eq!(
        body,
        format!(
            "2026-10-18 12:05 JST (sent late)\n\n津波警報を発表しました。\n\nSource: Japan Meteorological Agency. {NOTICE}"
        )
    );
}
