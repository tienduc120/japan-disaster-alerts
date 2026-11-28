use alerts_application::{Activity, Health, Outcome, Snapshot, SourceLine};

use super::{StatusFile, StatusFileError};
use crate::test_folder::TestFolder;

fn snapshot() -> Snapshot {
    let activity = |outcome: Outcome| Activity {
        when: "2026-10-18T05:00:24Z".parse().unwrap(),
        label: "Earthquake early warning".to_owned(),
        title: "【緊急地震速報（警報）】".to_owned(),
        text: "【緊急地震速報（警報）】\n震央地名：千葉県東方沖".to_owned(),
        outcome,
    };
    Snapshot {
        watching: true,
        sources: vec![
            SourceLine {
                health: Health::Up,
                text: "JMA feeds: OK".to_owned(),
            },
            SourceLine {
                health: Health::Down,
                text: "Early-warning stream: NOT connected".to_owned(),
            },
            SourceLine {
                health: Health::Starting,
                text: "connecting".to_owned(),
            },
        ],
        recent: vec![
            activity(Outcome::Sent),
            activity(Outcome::NotSent {
                reason: "outside the chosen places",
                elsewhere: true,
            }),
            activity(Outcome::CouldNotSend {
                reason: "the webhook failed: it is down".to_owned(),
            }),
        ],
    }
}

#[test]
fn nothing_written_yet_is_none() {
    let folder = TestFolder::new();

    assert_eq!(StatusFile::new(folder.file("status.json")).read().unwrap(), None);
}

#[test]
fn what_the_background_wrote_the_window_reads_back() {
    let folder = TestFolder::new();
    let file = StatusFile::new(folder.file("status.json"));

    file.write(&snapshot()).unwrap();

    assert_eq!(file.read().unwrap(), Some(snapshot()));
}

#[test]
fn a_reason_the_window_does_not_know_reads_as_held_back() {
    let folder = TestFolder::new();
    let path = folder.file("status.json");
    std::fs::write(
        &path,
        r#"{"watching":false,"sources":[],"recent":[{"when":"2026-10-18T05:00:24Z","label":"l","title":"t","text":"x","outcome":"not_sent","reason":"a newer reason","elsewhere":false}]}"#,
    )
    .unwrap();

    let read = StatusFile::new(path).read().unwrap().unwrap();

    assert!(
        matches!(read.recent[0].outcome, Outcome::NotSent { elsewhere: false, .. }),
        "{:?}",
        read.recent[0].outcome
    );
}

#[test]
fn a_damaged_status_is_reported() {
    let folder = TestFolder::new();
    let path = folder.file("status.json");
    std::fs::write(&path, "{").unwrap();

    assert!(matches!(StatusFile::new(path).read(), Err(StatusFileError::Damaged(_))));
}
