//! The items of the menu bar, and the one that the user selects. See docs/menu-bar.md

const FIRST_COLUMN: usize = 1;
const GAP: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    End,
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
    Selected,
}

/// One item on the bar. The column is the number of characters before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub column: usize,
    pub label: &'static str,
    pub look: Look,
}

pub struct Menu {
    entries: Vec<(Item, &'static str)>,
    /// The index of the selected item. The selection is closed without it.
    selected: Option<usize>,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            entries: vec![(Item::End, "End")],
            selected: None,
        }
    }
}

impl Menu {
    pub fn is_open(&self) -> bool {
        self.selected.is_some()
    }

    /// Gives the item that the user starts.
    pub fn press(&mut self, key: Key) -> Option<Item> {
        let Some(selected) = self.selected else {
            if key == Key::Menu {
                self.selected = Some(0);
            }
            return None;
        };
        let count = self.entries.len();
        match key {
            Key::Left => self.selected = Some((selected + count - 1) % count),
            Key::Right => self.selected = Some((selected + 1) % count),
            Key::Menu | Key::Close => self.selected = None,
            Key::Start => {
                self.selected = None;
                return self.entries.get(selected).map(|&(item, _)| item);
            }
        }
        None
    }

    /// Gives the item at this column.
    pub fn click(&mut self, column: usize) -> Option<Item> {
        let index = self.texts().iter().position(|text| {
            let end = text.column + text.label.len();
            (text.column..end).contains(&column)
        })?;
        self.selected = None;
        self.entries.get(index).map(|&(item, _)| item)
    }

    pub fn texts(&self) -> Vec<Text> {
        let mut column = FIRST_COLUMN;
        let text = |(index, &(_, label)): (usize, &(Item, &'static str))| {
            let look = if self.selected == Some(index) {
                Look::Selected
            } else {
                Look::Usual
            };
            let text = Text {
                column,
                label,
                look,
            };
            column += label.len() + GAP;
            text
        };
        self.entries.iter().enumerate().map(text).collect()
    }
}
