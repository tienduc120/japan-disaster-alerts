use super::Theme;

#[test]
fn the_theme_button_switches_to_the_other_theme() {
    assert_eq!(Theme::Light.toggled(), Theme::Dark);
    assert_eq!(Theme::Dark.toggled(), Theme::Light);
}
