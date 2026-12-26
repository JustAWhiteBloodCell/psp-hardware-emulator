//! The list of the discs.

use crate::{
    app::{FoundDisc, Launcher},
    parts,
};
use gpui::{Div, div, prelude::*};

pub fn render(launcher: &Launcher) -> Div {
    let page = div().flex().flex_col().gap_3().child(parts::title("Discs"));
    if launcher.discs.is_empty() {
        let text = format!(
            "There is no disc yet. Put your ISO files into this folder: {}",
            launcher.place.discs().display()
        );
        return page.child(parts::empty(text));
    }
    page.children(launcher.discs.iter().map(row))
}

fn row((path, disc): &FoundDisc) -> Div {
    match disc {
        Ok(disc) => {
            let detail = disc.firmware.map_or_else(
                || "It does not tell the necessary firmware".to_owned(),
                |version| format!("It needs firmware {version} or newer"),
            );
            parts::row(disc.title.clone(), detail, Vec::new())
        }
        Err(error) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let detail = div().text_color(parts::danger()).child(error.to_string());
            parts::row(name.into_owned(), detail, Vec::new())
        }
    }
}
