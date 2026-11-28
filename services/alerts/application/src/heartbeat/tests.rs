use alerts_domain::{Intensity, Location, Prefecture};

use super::{StatusReport, status_text};

#[test]
fn the_status_says_since_when_what_is_watched_how_many_were_sent_and_how_each_source_is() {
    let tokyo = Prefecture::from_code(13).unwrap();
    let sources = ["JMA feeds: working".to_owned(), "Early warnings: connecting".to_owned()];

    let text = status_text(&StatusReport {
        started: "2026-10-18T03:00:00Z".parse().unwrap(),
        location: Location::of([tokyo]).unwrap(),
        threshold: Intensity::FiveLower,
        sent: 3,
        sources: &sources,
    });

    assert_eq!(
        text,
        "Japan Disaster Alerts is running (since 2026-10-18 12:00 JST).\n\
         Watching: Tokyo (earthquake reports from 5弱).\n\
         Alerts sent since then: 3.\n\
         JMA feeds: working\n\
         Early warnings: connecting\n\
         This is a status message, not an alert."
    );
}
