use psp::menu::{Item, Key, Look, Menu};

#[test]
fn the_bar_shows_its_items_in_one_line() {
    let texts = Menu::default().texts();
    let labels: Vec<_> = texts.iter().map(|text| (text.column, text.label)).collect();
    assert_eq!(labels, [(1, "End")]);
    assert!(texts.iter().all(|text| text.look == Look::Usual));
}

#[test]
fn the_selected_item_has_a_different_look() {
    let mut menu = Menu::default();
    assert_eq!(menu.press(Key::Menu), None);
    assert!(menu.is_open());
    assert_eq!(menu.texts()[0].look, Look::Selected);
}

#[test]
fn the_same_key_or_the_close_key_closes_the_selection() {
    for key in [Key::Menu, Key::Close] {
        let mut menu = Menu::default();
        menu.press(Key::Menu);
        assert!(menu.is_open());
        assert_eq!(menu.press(key), None);
        assert!(!menu.is_open(), "{key:?}");
    }
}

#[test]
fn the_start_key_starts_the_selected_item_and_closes_the_selection() {
    let mut menu = Menu::default();
    assert_eq!(menu.press(Key::Start), None);
    menu.press(Key::Menu);
    assert_eq!(menu.press(Key::Start), Some(Item::End));
    assert!(!menu.is_open());
}

#[test]
fn a_click_starts_only_the_item_below_the_mouse() {
    let mut menu = Menu::default();
    for column in [0, 4, 59, usize::MAX] {
        assert_eq!(menu.click(column), None, "{column}");
    }
    for column in 1..4 {
        assert_eq!(menu.click(column), Some(Item::End), "{column}");
    }
}
