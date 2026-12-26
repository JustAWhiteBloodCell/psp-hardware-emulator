mod common;

use common::Folder;
use launcher_core::disc_list::DiscList;
use std::path::{Path, PathBuf};

#[test]
fn a_disc_stays_in_the_list_until_the_person_removes_it() {
    let folder = Folder::new();
    let file = folder.path().join("firmware/discs.txt");
    let (first, second) = (Path::new("/a b/1.iso"), Path::new("/2.iso"));
    let list = DiscList::new(&file);
    assert_eq!(list.paths().unwrap(), Vec::<PathBuf>::new());
    for disc in [first, second, first] {
        list.add(disc).unwrap();
    }
    let list = DiscList::new(&file);
    assert_eq!(list.paths().unwrap(), [first, second]);
    list.remove(first).unwrap();
    assert_eq!(list.paths().unwrap(), [second]);
}

#[test]
fn a_path_with_two_lines_changes_nothing() {
    let folder = Folder::new();
    let list = DiscList::new(&folder.path().join("discs.txt"));
    list.add(Path::new("/1.iso")).unwrap();
    assert!(list.add(Path::new("/a\nb.iso")).is_err());
    assert_eq!(list.paths().unwrap().len(), 1);
}
