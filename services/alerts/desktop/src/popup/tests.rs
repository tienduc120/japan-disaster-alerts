use super::{decode_popup, encode_popup};

#[test]
fn the_title_and_text_reach_the_helper_unchanged() {
    let text = "2026-10-18 12:05 JST\n\n津波警報を発表しました。\n\nSource: Japan Meteorological Agency.";

    let encoded = encode_popup("Japan Disaster Alerts: Tsunami warning", text);

    assert_eq!(decode_popup(&encoded), ("Japan Disaster Alerts: Tsunami warning", text));
}

#[test]
fn input_with_no_line_break_is_all_title() {
    assert_eq!(decode_popup("only a title"), ("only a title", ""));
}
