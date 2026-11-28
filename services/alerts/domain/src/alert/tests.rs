use alloc::string::String;

use jiff::Timestamp;

use super::{Alert, AlertError, AlertId};

fn at() -> Timestamp {
    Timestamp::from_second(1_700_000_000).unwrap()
}

#[test]
fn a_alert_keeps_its_trimmed_name_and_the_time_it_was_given() {
    let id = AlertId::new("n-1").unwrap();

    let alert = Alert::new(id.clone(), "  groceries ", at()).unwrap();

    assert_eq!((alert.id(), alert.name(), alert.created_at()), (&id, "groceries", at()));
}

#[test]
fn a_blank_name_is_refused() {
    let id = AlertId::new("n-1").unwrap();

    assert_eq!(Alert::new(id, "   ", at()), Err(AlertError::EmptyName));
}

#[test]
fn a_blank_id_is_refused() {
    assert_eq!(AlertId::new(" "), Err(AlertError::EmptyId));
}

#[test]
fn restore_rebuilds_a_stored_value_exactly_as_given() {
    let id = AlertId::new("n-1").unwrap();

    let alert = Alert::restore(id.clone(), String::from("groceries"), at());

    assert_eq!(alert, Alert::new(id, "groceries", at()).unwrap());
}
