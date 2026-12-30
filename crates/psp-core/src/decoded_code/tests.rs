use super::{DecodedCode, PAGE_WORDS};
use crate::cpu::{Decoded, Instruction};

const PAGE: usize = PAGE_WORDS * 4;
const RAM: usize = 32 << 20;

/// `addiu v0, v0, value`
fn add(value: usize) -> Decoded {
    let instruction = Decoded::new(Instruction(0x2442_0000 | value as u32));
    assert!(!instruction.is_empty());
    instruction
}

/// A program can use code in all pages again and again, and the emulator decodes it only one time.
#[test]
fn no_page_of_the_main_ram_replaces_a_different_one() {
    let mut code = DecodedCode::new(RAM);
    for page in 0..RAM / PAGE {
        code.keep(page * PAGE + 8, add(page));
    }
    for page in 0..RAM / PAGE {
        assert_eq!(code.get(page * PAGE + 8), add(page), "page {page}");
        assert!(code.get(page * PAGE + 4).is_empty(), "page {page}");
    }
}

#[test]
fn only_the_pages_with_code_need_memory() {
    let mut code = DecodedCode::new(RAM);
    assert_eq!(code.entries.len(), 0);
    let place = code.entries.as_ptr();
    for page in [8000, 3, 8000] {
        code.keep(page * PAGE, add(1));
    }
    assert_eq!(code.entries.len(), 2 * PAGE_WORDS);
    code.forget_all();
    code.keep(0, add(1));
    assert_eq!(code.entries.len(), PAGE_WORDS);
    assert_eq!(code.entries.as_ptr(), place, "a step moved the entries");
}

/// The ends of the range are inside of a word. A fast run possibly keeps the place of a page.
#[test]
fn a_write_removes_only_its_words() {
    let mut code = DecodedCode::new(RAM);
    let words = 0..3 * PAGE_WORDS;
    for word in words.clone() {
        code.keep(word * 4, add(word));
    }
    let places = [0, 1, 2].map(|page| code.first_entry(page * PAGE));
    let (first, last) = (PAGE_WORDS - 2, 2 * PAGE_WORDS + 1);
    code.forget(first * 4 + 3, (last - first) * 4 - 2);
    for word in words {
        let is_changed = (first..=last).contains(&word);
        assert_eq!(code.get(word * 4).is_empty(), is_changed, "word {word}");
    }
    assert_eq!([0, 1, 2].map(|page| code.first_entry(page * PAGE)), places);
}

#[test]
fn a_write_to_a_page_without_code_uses_no_memory() {
    let mut code = DecodedCode::new(RAM);
    code.forget(0, RAM);
    code.forget_word(4);
    assert_eq!(code.entries.len(), 0);
}
