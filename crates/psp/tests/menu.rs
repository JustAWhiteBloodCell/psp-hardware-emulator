use psp::menu::{Item, Key, Look, Menu, Place, Status};

fn menu_with_stick(place: Place) -> Menu {
    let mut menu = Menu::default();
    menu.show(Status { stick: Some(place) });
    menu
}

fn looks(menu: &Menu) -> Vec<(&'static str, Look)> {
    let texts = menu.texts();
    texts.iter().map(|text| (text.label, text.look)).collect()
}

#[test]
fn the_bar_shows_its_items_in_one_line() {
    let texts = menu_with_stick(Place::Inside).texts();
    let labels: Vec<_> = texts.iter().map(|text| (text.column, text.label)).collect();
    assert_eq!(labels, [(1, "Remove stick"), (15, "End")]);
    assert!(texts.iter().all(|text| text.look == Look::Usual));
}

#[test]
fn the_label_tells_what_the_item_does() {
    let labels = |place| looks(&menu_with_stick(place))[0].0;
    assert_eq!(labels(Place::Inside), "Remove stick");
    assert_eq!(labels(Place::Outside), "Insert stick");
}

#[test]
fn the_selected_item_has_a_different_look() {
    let mut menu = menu_with_stick(Place::Outside);
    assert_eq!(menu.press(Key::Menu), None);
    assert!(menu.is_open());
    let expected = [("Insert stick", Look::Selected), ("End", Look::Usual)];
    assert_eq!(looks(&menu), expected);
}

#[test]
fn the_arrows_select_the_next_item_and_start_again_at_the_end() {
    for key in [Key::Left, Key::Right] {
        let mut menu = menu_with_stick(Place::Inside);
        menu.press(Key::Menu);
        assert_eq!(menu.press(key), None);
        assert_eq!(looks(&menu)[1].1, Look::Selected, "{key:?}");
        assert_eq!(menu.press(key), None);
        assert_eq!(menu.press(Key::Start), Some(Item::Stick), "{key:?}");
    }
}

#[test]
fn the_user_cannot_select_an_item_that_cannot_operate() {
    let mut menu = Menu::default();
    let expected = [("Insert stick", Look::Unavailable), ("End", Look::Usual)];
    assert_eq!(looks(&menu), expected);
    assert_eq!(menu.click(5), None);
    menu.press(Key::Menu);
    for key in [Key::Left, Key::Right] {
        menu.press(key);
        assert_eq!(looks(&menu)[1].1, Look::Selected, "{key:?}");
    }
}

/// The run can end while the user selects an item.
#[test]
fn the_selection_closes_if_its_item_cannot_operate_any_more() {
    let mut menu = menu_with_stick(Place::Inside);
    menu.press(Key::Menu);
    menu.show(Status::default());
    assert!(!menu.is_open());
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
    for column in [0, 13, 14, 18, 59, usize::MAX] {
        assert_eq!(menu.click(column), None, "{column}");
    }
    for column in 15..18 {
        assert_eq!(menu.click(column), Some(Item::End), "{column}");
    }
}
