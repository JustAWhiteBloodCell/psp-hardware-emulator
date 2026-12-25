//! The items of the menu bar, and the one that the user selects. See docs/menu-bar.md

const FIRST_COLUMN: usize = 1;
const GAP: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Stick,
    Disc,
    Power,
    End,
}

/// The parts of the console that the menu can change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// `None` if there is no image, or if the run is complete.
    pub stick: Option<Place>,
    pub disc: Option<Place>,
    /// The machine takes no buttons after the last step.
    pub is_running: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Inside,
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Opens and closes the selection.
    Menu,
    Left,
    Right,
    Start,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Usual,
    /// The item cannot operate now.
    Unavailable,
    Selected,
}

/// One item on the bar. The column is the number of characters before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub column: usize,
    pub label: &'static str,
    pub look: Look,
}

struct Entry {
    item: Item,
    label: &'static str,
    can_operate: bool,
}

#[derive(Default)]
pub struct Menu {
    status: Status,
    /// The selection is closed without an item.
    selected: Option<Item>,
}

impl Menu {
    /// Changes the items to agree with the console.
    pub fn show(&mut self, status: Status) {
        self.status = status;
        self.selected = self.selected.filter(|&item| self.can_operate(item));
    }

    pub fn is_open(&self) -> bool {
        self.selected.is_some()
    }

    /// Gives the item that the user starts.
    pub fn press(&mut self, key: Key) -> Option<Item> {
        let Some(selected) = self.selected else {
            if key == Key::Menu {
                self.selected = self.items().first().copied();
            }
            return None;
        };
        match key {
            Key::Left => self.selected = after(self.items().iter().rev(), selected),
            Key::Right => self.selected = after(self.items().iter(), selected),
            Key::Menu | Key::Close => self.selected = None,
            Key::Start => return self.selected.take(),
        }
        None
    }

    /// Gives the item at this column.
    pub fn click(&mut self, column: usize) -> Option<Item> {
        let index = self.texts().iter().position(|text| {
            let end = text.column + text.label.len();
            (text.column..end).contains(&column)
        })?;
        let item = self.entries().get(index)?.item;
        if !self.can_operate(item) {
            return None;
        }
        self.selected = None;
        Some(item)
    }

    pub fn texts(&self) -> Vec<Text> {
        let mut column = FIRST_COLUMN;
        let text = |entry: Entry| {
            let text = Text {
                column,
                label: entry.label,
                look: self.look(&entry),
            };
            column += entry.label.len() + GAP;
            text
        };
        self.entries().into_iter().map(text).collect()
    }

    fn look(&self, entry: &Entry) -> Look {
        if !entry.can_operate {
            Look::Unavailable
        } else if self.selected == Some(entry.item) {
            Look::Selected
        } else {
            Look::Usual
        }
    }

    fn entries(&self) -> [Entry; 4] {
        let Status {
            stick,
            disc,
            is_running,
        } = self.status;
        let power = Entry {
            item: Item::Power,
            label: "Power",
            can_operate: is_running,
        };
        let end = Entry {
            item: Item::End,
            label: "End",
            can_operate: true,
        };
        [
            medium(Item::Stick, stick, ["Insert stick", "Remove stick"]),
            medium(Item::Disc, disc, ["Insert disc", "Remove disc"]),
            power,
            end,
        ]
    }

    /// The items that can operate now.
    fn items(&self) -> Vec<Item> {
        let entries = self.entries().into_iter();
        let entries = entries.filter(|entry| entry.can_operate);
        entries.map(|entry| entry.item).collect()
    }

    fn can_operate(&self, item: Item) -> bool {
        self.items().contains(&item)
    }
}

fn medium(item: Item, place: Option<Place>, [insert, remove]: [&'static str; 2]) -> Entry {
    Entry {
        item,
        label: match place {
            Some(Place::Inside) => remove,
            Some(Place::Outside) | None => insert,
        },
        can_operate: place.is_some(),
    }
}

/// The item after this one. The first item is after the last one.
fn after<'a>(items: impl Iterator<Item = &'a Item> + Clone, selected: Item) -> Option<Item> {
    let mut items = items.cycle().skip_while(move |&&item| item != selected);
    items.nth(1).copied()
}
