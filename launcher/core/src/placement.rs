//! The place of a file on a Memory Stick, so that the PSP finds it.

use std::path::Path;

pub const PROGRAMS: &str = "PSP/GAME";
pub const SAVED_GAMES: &str = "PSP/SAVEDATA";
const PACKAGE: &str = "EBOOT.PBP";
const USUAL_NAME: &str = "PROGRAM";

pub(crate) fn is_usual(folder: &str) -> bool {
    [PROGRAMS, SAVED_GAMES].contains(&folder)
}

/// Gives the folder on the stick for `source`. `open` is the folder that the person sees.
/// The PSP finds a package only in a folder of its own.
pub fn folder_for(source: &Path, open: &str) -> String {
    // A folder with a package is a program too, for example "COLORS%" for 1.50.
    if open.is_empty() && source.join(PACKAGE).is_file() {
        return PROGRAMS.to_owned();
    }
    let is_package = source
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(PACKAGE));
    if is_package && (open.is_empty() || open.eq_ignore_ascii_case(PROGRAMS)) {
        let folder = source.parent().and_then(Path::file_name);
        let name = folder.and_then(|name| name.to_str()).unwrap_or(USUAL_NAME);
        return format!("{PROGRAMS}/{name}");
    }
    open.to_owned()
}
