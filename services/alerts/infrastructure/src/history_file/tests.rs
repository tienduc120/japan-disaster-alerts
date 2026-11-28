use std::sync::Arc;

use alerts_application::History;
use alerts_domain::{AlertId, REMEMBER_FOR};
use jiff::{SignedDuration, Timestamp};

use super::{HistoryFile, HistoryFileError};
use crate::test_folder::TestFolder;

fn at() -> Timestamp {
    "2026-10-18T03:00:00Z".parse().unwrap()
}

fn id(raw: &str) -> AlertId {
    AlertId::new(raw).unwrap()
}

#[test]
fn a_first_run_has_no_history() {
    let folder = TestFolder::new();

    let (history, problem) = HistoryFile::open(folder.file("history.json"));

    assert!(problem.is_none());
    assert_eq!((history.horizon(), history.sent()), (None, vec![]));
}

#[tokio::test]
async fn what_was_saved_is_there_after_a_restart() {
    let folder = TestFolder::new();
    let path = folder.file("history.json");
    let (history, _) = HistoryFile::open(path.clone());

    history.set_horizon(at()).unwrap();
    history.mark_sent(&id("eq-1"), at()).await.unwrap();
    let (restarted, problem) = HistoryFile::open(path);

    assert!(problem.is_none());
    assert_eq!(restarted.horizon(), Some(at()));
    assert_eq!(restarted.sent(), vec![(id("eq-1"), at())]);
}

#[test]
fn a_damaged_file_gives_a_usable_empty_history_and_an_error() {
    let folder = TestFolder::new();
    let path = folder.file("history.json");
    std::fs::write(&path, "{\"sent\": [").unwrap();

    let (history, problem) = HistoryFile::open(path);

    assert!(matches!(problem, Some(HistoryFileError::Damaged(_))), "{problem:?}");
    assert_eq!(history.sent(), vec![]);
    assert!(history.set_horizon(at()).is_ok(), "saving replaces the damaged file");
}

#[test]
fn a_file_with_a_byte_order_mark_is_still_read() {
    let folder = TestFolder::new();
    let path = folder.file("history.json");
    std::fs::write(
        &path,
        b"\xef\xbb\xbf{\"version\":1,\"horizon\":\"2026-10-18T03:00:00Z\",\"sent\":{}}",
    )
    .unwrap();

    let (history, problem) = HistoryFile::open(path);

    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(history.horizon(), Some(at()));
}

#[tokio::test]
async fn sent_alerts_older_than_a_day_are_dropped_so_the_file_stays_small() {
    let folder = TestFolder::new();
    let (history, _) = HistoryFile::open(folder.file("history.json"));

    history.mark_sent(&id("old"), at()).await.unwrap();
    history
        .mark_sent(&id("new"), at() + REMEMBER_FOR + SignedDuration::from_mins(1))
        .await
        .unwrap();

    assert_eq!(
        history.sent().into_iter().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![id("new")]
    );
}

#[tokio::test]
async fn saving_leaves_no_partial_file_or_litter() {
    let folder = TestFolder::new();
    let (history, _) = HistoryFile::open(folder.file("history.json"));

    history.set_horizon(at()).unwrap();
    history.mark_sent(&id("eq-1"), at()).await.unwrap();

    assert_eq!(folder.names(), ["history.json"]);
}

#[tokio::test]
async fn a_place_that_cannot_be_written_is_an_error_but_memory_still_works() {
    let folder = TestFolder::new();
    std::fs::write(folder.file("blocker"), "a file where a folder should be").unwrap();
    let (history, _) = HistoryFile::open(folder.file("blocker").join("history.json"));

    let saved = history.mark_sent(&id("eq-1"), at()).await;

    assert!(saved.is_err());
    assert_eq!(
        history.sent(),
        vec![(id("eq-1"), at())],
        "the alert is still remembered while the program runs"
    );
}

#[tokio::test]
async fn several_sources_can_record_at_once() {
    let folder = TestFolder::new();
    let (history, _) = HistoryFile::open(folder.file("history.json"));
    let history = Arc::new(history);

    let tasks: Vec<_> = (0..8)
        .map(|i| {
            let history = Arc::clone(&history);
            async move { history.mark_sent(&id(&format!("eq-{i}")), at()).await }
        })
        .collect();
    for task in tasks {
        task.await.unwrap();
    }

    assert_eq!(history.sent().len(), 8);
}

#[test]
fn an_imported_history_keeps_its_own_horizon_and_alerts_in_one_save() {
    let folder = TestFolder::new();
    let path = folder.file("history.json");
    let (history, _) = HistoryFile::open(path.clone());
    let older = at() - SignedDuration::from_hours(30);

    history
        .import(Some(at()), &[(id("old"), older), (id("eq-1"), at())])
        .unwrap();
    let (restarted, _) = HistoryFile::open(path);

    assert_eq!(restarted.horizon(), Some(at()));
    assert_eq!(
        restarted.sent(),
        vec![(id("eq-1"), at())],
        "an alert older than the memory is left behind"
    );
}

#[test]
fn an_import_never_moves_a_horizon_this_program_already_has() {
    let folder = TestFolder::new();
    let (history, _) = HistoryFile::open(folder.file("history.json"));
    history.set_horizon(at()).unwrap();

    history.import(Some(at() - SignedDuration::from_hours(1)), &[]).unwrap();

    assert_eq!(history.horizon(), Some(at()));
}
