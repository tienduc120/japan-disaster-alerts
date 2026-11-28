use super::AppMessage;

const ALL: [AppMessage; 4] = [
    AppMessage::Reload,
    AppMessage::ShowSettings,
    AppMessage::Quit,
    AppMessage::Wake,
];

#[test]
fn every_message_survives_its_code() {
    for message in ALL {
        assert_eq!(AppMessage::decode(message.encode()), Some(message), "{message:?}");
    }
}

#[test]
fn an_unknown_code_is_ignored() {
    assert_eq!(AppMessage::decode(0), None, "zero is no message");
    assert_eq!(
        AppMessage::decode(usize::MAX),
        None,
        "a code from another version is not ours"
    );
}

#[test]
fn no_two_messages_share_a_code() {
    let mut codes: Vec<usize> = ALL.map(AppMessage::encode).to_vec();
    codes.sort_unstable();
    codes.dedup();

    assert_eq!(codes.len(), ALL.len());
}
