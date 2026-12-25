use psp::menu::{Item, Key, Look, Menu, Place, Status};

fn menu_with(stick: Place, disc: Place) -> Menu {
    let mut menu = Menu::default();
    menu.show(Status {
        stick: Some(stick),
        disc: Some(disc),
        is_running: true,
        has_state_file: true,
    });
    menu
}

fn looks(menu: &Menu) -> Vec<(&'static str, Look)> {
    let texts = menu.texts();
    texts.iter().map(|text| (text.label, text.look)).collect()
}

#[test]
fn the_bar_shows_its_items_in_one_line() {
    let texts = menu_with(Place::Inside, Place::Inside).texts();
    let labels: Vec<_> = texts.iter().map(|text| (text.column, text.label)).collect();
    assert_eq!(
        labels,
        [
            (1, "Remove stick"),
            (15, "Remove disc"),
            (28, "Power"),
            (35, "Save"),
            (41, "Load"),
            (47, "End")
        ]
    );
    assert!(texts.iter().all(|text| text.look == Look::Usual));
}

#[test]
fn the_label_tells_what_the_item_does() {
    let labels = |stick, disc| {
        let looks = looks(&menu_with(stick, disc));
        (looks[0].0, looks[1].0)
    };
    let inside_and_outside = labels(Place::Inside, Place::Outside);
    assert_eq!(inside_and_outside, ("Remove stick", "Insert disc"));
    let outside_and_inside = labels(Place::Outside, Place::Inside);
    assert_eq!(outside_and_inside, ("Insert stick", "Remove disc"));
}

#[test]
fn the_selected_item_has_a_different_look() {
    let mut menu = menu_with(Place::Outside, Place::Inside);
    assert_eq!(menu.press(Key::Menu), None);
    assert!(menu.is_open());
    let expected = [
        ("Insert stick", Look::Selected),
        ("Remove disc", Look::Usual),
        ("Power", Look::Usual),
        ("Save", Look::Usual),
        ("Load", Look::Usual),
        ("End", Look::Usual),
    ];
    assert_eq!(looks(&menu), expected);
}

#[test]
fn the_arrows_select_the_next_item_and_start_again_at_the_end() {
    let items = [
        Item::Stick,
        Item::Disc,
        Item::Power,
        Item::Save,
        Item::Load,
        Item::End,
        Item::Stick,
    ];
    let mut reverse = items;
    reverse.reverse();
    for (key, items) in [(Key::Right, items), (Key::Left, reverse)] {
        for (count, item) in items.into_iter().enumerate() {
            let mut menu = menu_with(Place::Inside, Place::Inside);
            menu.press(Key::Menu);
            for _ in 0..count {
                assert_eq!(menu.press(key), None);
            }
            assert_eq!(menu.press(Key::Start), Some(item), "{key:?} {count}");
        }
    }
}

#[test]
fn the_arrows_go_past_an_item_that_cannot_operate() {
    let mut menu = Menu::default();
    let stick = Some(Place::Inside);
    menu.show(Status {
        stick,
        ..Status::default()
    });
    menu.press(Key::Menu);
    menu.press(Key::Right);
    assert_eq!(menu.press(Key::Start), Some(Item::End));
}

#[test]
fn the_user_cannot_select_an_item_that_cannot_operate() {
    let mut menu = Menu::default();
    let expected = [
        ("Insert stick", Look::Unavailable),
        ("Insert disc", Look::Unavailable),
        ("Power", Look::Unavailable),
        ("Save", Look::Unavailable),
        ("Load", Look::Unavailable),
        ("End", Look::Usual),
    ];
    assert_eq!(looks(&menu), expected);
    assert_eq!(menu.click(5), None);
    assert_eq!(menu.click(20), None);
    menu.press(Key::Menu);
    for key in [Key::Left, Key::Right] {
        menu.press(key);
        assert_eq!(looks(&menu)[5].1, Look::Selected, "{key:?}");
    }
}

/// The run can end while the user selects an item.
#[test]
fn the_selection_closes_if_its_item_cannot_operate_any_more() {
    let mut menu = menu_with(Place::Inside, Place::Inside);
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
    for column in [0, 13, 14, 26, 27, 30, 33, 36, 42, 46, 50, 59, usize::MAX] {
        assert_eq!(menu.click(column), None, "{column}");
    }
    for column in 47..50 {
        assert_eq!(menu.click(column), Some(Item::End), "{column}");
    }
}

/// The first click or key only removes the message, because the user does not see the items.
#[test]
fn a_message_covers_the_items_until_the_next_click_or_key() {
    let click = |menu: &mut Menu| menu.click(48);
    let key = |menu: &mut Menu| menu.press(Key::Menu);
    for remove in [click, key] {
        let mut menu = menu_with(Place::Inside, Place::Inside);
        menu.press(Key::Menu);
        menu.show_message("The load failed");
        assert_eq!(menu.message(), Some("The load failed"));
        assert!(!menu.is_open());
        assert_eq!(remove(&mut menu), None);
        assert_eq!(menu.message(), None);
        assert!(!menu.is_open());
        assert_eq!(menu.click(48), Some(Item::End));
    }
}

/// The font of SDL has no other characters, and a line has 60.
#[test]
fn a_message_has_one_line_of_characters_that_the_bar_can_show() {
    let mut menu = Menu::default();
    menu.show_message(&format!("\u{e9}t\u{e9}\n{}", "x".repeat(100)));
    let expected = format!("?t? {}...", "x".repeat(51));
    assert_eq!(menu.message(), Some(expected.as_str()));
    assert_eq!(expected.len(), 58);
}

/// The menu gets the status one time for each frame.
fn show_frames(menu: &mut Menu, count: u32) {
    for _ in 0..count {
        menu.show(Status::default());
    }
}

#[test]
fn the_bar_tells_for_two_seconds_that_the_state_is_saved() {
    let mut menu = Menu::default();
    assert_eq!(menu.note(), None);
    menu.show_saved();
    show_frames(&mut menu, 119);
    assert_eq!(menu.note().map(|note| note.label), Some("Saved"));
    show_frames(&mut menu, 1);
    assert_eq!(menu.note(), None);
    show_frames(&mut menu, 1);
    assert_eq!(menu.note(), None);
}

#[test]
fn a_second_save_shows_the_note_for_the_full_time_again() {
    let mut menu = Menu::default();
    menu.show_saved();
    show_frames(&mut menu, 100);
    menu.show_saved();
    show_frames(&mut menu, 100);
    assert!(menu.note().is_some());
}

#[test]
fn the_items_operate_while_the_bar_shows_the_note() {
    let mut menu = menu_with(Place::Inside, Place::Inside);
    menu.show_saved();
    let note = menu.note().expect("the note");
    let last = *menu.texts().last().expect("the last item");
    assert!(note.column > last.column + last.label.len());
    assert!(note.column + note.label.len() < 60);
    assert_eq!(menu.click(note.column), None);
    assert_eq!(menu.click(42), Some(Item::Load));
    menu.press(Key::Menu);
    assert!(menu.is_open());
}

/// The note is about a different save.
#[test]
fn an_error_removes_the_note() {
    let mut menu = Menu::default();
    menu.show_saved();
    menu.show_message("no save");
    assert_eq!(menu.click(0), None);
    assert_eq!(menu.message(), None);
    assert_eq!(menu.note(), None);
}
