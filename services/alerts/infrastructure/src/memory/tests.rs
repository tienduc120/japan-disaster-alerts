use alerts_application::{AlertRepository as _, SaveError};
use alerts_domain::{Alert, AlertId};
use jiff::Timestamp;

use super::MemoryAlertRepository;

fn alert(id: &str) -> Alert {
    Alert::new(
        AlertId::new(id).unwrap(),
        "groceries",
        Timestamp::from_second(1_700_000_000).unwrap(),
    )
    .unwrap()
}

#[tokio::test]
async fn a_new_alert_is_saved_and_a_second_save_of_its_id_is_a_conflict() {
    let repo = MemoryAlertRepository::default();

    repo.save(&alert("n-1")).await.unwrap();
    let again = repo.save(&alert("n-1")).await;

    assert!(matches!(again, Err(SaveError::AlreadyExists)), "{again:?}");
}

#[tokio::test]
async fn different_ids_do_not_conflict() {
    let repo = MemoryAlertRepository::default();

    repo.save(&alert("n-1")).await.unwrap();
    repo.save(&alert("n-2")).await.unwrap();
}
