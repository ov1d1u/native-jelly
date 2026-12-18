//! Arabic for a renderer that only advances left to right (#102): SDL_ttf has no shaper and no
//! bidi pass, so [`visual`] does both before a string reaches it. Letters become their joined
//! presentation forms (U+FB50–FEFC, all in `fonts/subs/NotoSansArabic-Bold.ttf`), then the line
//! is put in visual order. Harakat are dropped: without GPOS they would not sit on their letters.
//!
//! Every string is one line with the direction of its first strong character; alignment is the
//! caller's and does not mirror. Subtitles do not come through here (libass shapes its own).
use std::borrow::Cow;
use unicode_bidi::BidiInfo;

/// `(first presentation form, number of forms)`: 1 joins nothing, 2 joins the letter before
/// (isolated, final), 4 joins both sides (isolated, final, initial, medial).
fn forms(c: char) -> Option<(u32, u32)> {
    Some(match c {
        '\u{621}' => (0xFE80, 1),
        '\u{622}' => (0xFE81, 2),
        '\u{623}' => (0xFE83, 2),
        '\u{624}' => (0xFE85, 2),
        '\u{625}' => (0xFE87, 2),
        '\u{626}' => (0xFE89, 4),
        '\u{627}' => (0xFE8D, 2),
        '\u{628}' => (0xFE8F, 4),
        '\u{629}' => (0xFE93, 2),
        '\u{62a}' => (0xFE95, 4),
        '\u{62b}' => (0xFE99, 4),
        '\u{62c}' => (0xFE9D, 4),
        '\u{62d}' => (0xFEA1, 4),
        '\u{62e}' => (0xFEA5, 4),
        '\u{62f}' => (0xFEA9, 2),
        '\u{630}' => (0xFEAB, 2),
        '\u{631}' => (0xFEAD, 2),
        '\u{632}' => (0xFEAF, 2),
        '\u{633}' => (0xFEB1, 4),
        '\u{634}' => (0xFEB5, 4),
        '\u{635}' => (0xFEB9, 4),
        '\u{636}' => (0xFEBD, 4),
        '\u{637}' => (0xFEC1, 4),
        '\u{638}' => (0xFEC5, 4),
        '\u{639}' => (0xFEC9, 4),
        '\u{63a}' => (0xFECD, 4),
        '\u{641}' => (0xFED1, 4),
        '\u{642}' => (0xFED5, 4),
        '\u{643}' => (0xFED9, 4),
        '\u{644}' => (0xFEDD, 4),
        '\u{645}' => (0xFEE1, 4),
        '\u{646}' => (0xFEE5, 4),
        '\u{647}' => (0xFEE9, 4),
        '\u{648}' => (0xFEED, 2),
        '\u{649}' => (0xFEEF, 2),
        '\u{64a}' => (0xFEF1, 4),
        // Persian
        '\u{67e}' => (0xFB56, 4),
        '\u{686}' => (0xFB7A, 4),
        '\u{698}' => (0xFB8A, 2),
        '\u{6a9}' => (0xFB8E, 4),
        '\u{6af}' => (0xFB92, 4),
        '\u{6cc}' => (0xFBFC, 4),
        _ => return None,
    })
}

const TATWEEL: char = '\u{640}';
const LAM: char = '\u{644}';

/// The isolated form of the lam-alef ligature for `alef`; its final form is the next codepoint.
fn lam_alef(alef: char) -> Option<u32> {
    Some(match alef {
        '\u{622}' => 0xFEF5,
        '\u{623}' => 0xFEF7,
        '\u{625}' => 0xFEF9,
        '\u{627}' => 0xFEFB,
        _ => return None,
    })
}

fn shape(s: &str) -> String {
    let cs: Vec<char> = s.chars().filter(|c| !matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}')).collect();
    let joins_next = |c: char| c == TATWEEL || forms(c).is_some_and(|(_, n)| n == 4);
    let joins_prev = |c: char| c == TATWEEL || forms(c).is_some_and(|(_, n)| n >= 2);
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let before = i > 0 && joins_next(cs[i - 1]);
        if c == LAM {
            if let Some(lig) = cs.get(i + 1).and_then(|&a| lam_alef(a)) {
                out.extend(char::from_u32(lig + u32::from(before)));
                i += 2;
                continue;
            }
        }
        match forms(c) {
            Some((first, n)) => {
                let prev = before && n >= 2;
                let next = n == 4 && cs.get(i + 1).is_some_and(|&d| joins_prev(d));
                let form = match (prev, next) {
                    (false, false) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (true, true) => 3,
                };
                out.extend(char::from_u32(first + form));
            }
            None => out.push(c),
        }
        i += 1;
    }
    out
}

/// A bracket inside right-to-left text is drawn facing the other way.
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => c,
    }
}

/// `s` as a left-to-right renderer must draw it. A string with no Arabic is returned untouched.
pub(crate) fn visual(s: &str) -> Cow<'_, str> {
    if !s.chars().any(|c| matches!(c, '\u{600}'..='\u{6ff}')) {
        return Cow::Borrowed(s);
    }
    let shaped = shape(s);
    let info = BidiInfo::new(&shaped, None);
    let mut out = String::with_capacity(shaped.len());
    for para in &info.paragraphs {
        let levels = info.reordered_levels_per_char(para, para.range.clone());
        let chars: Vec<char> = shaped[para.range.clone()].chars().collect();
        for i in BidiInfo::reorder_visual(&levels) {
            out.push(if levels[i].is_rtl() { mirror(chars[i]) } else { chars[i] });
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_joined_and_reversed() {
        // meem-reh-hah-beh-alef: initial meem, final reh, initial hah, medial beh, final alef
        assert_eq!(visual("مرحبا"), "\u{FE8E}\u{FE92}\u{FEA3}\u{FEAE}\u{FEE3}");
    }

    #[test]
    fn lam_alef_is_one_glyph_and_harakat_are_dropped() {
        assert_eq!(visual("لا"), "\u{FEFB}");
        assert_eq!(visual("سَلام"), "\u{FEE1}\u{FEFC}\u{FEB3}");
    }

    #[test]
    fn numbers_latin_and_brackets_keep_their_reading_order() {
        assert_eq!(visual("دب (2024)"), "(2024) \u{FE8F}\u{FEA9}");
        assert_eq!(visual("Ep 3: دب"), "Ep 3: \u{FE8F}\u{FEA9}");
        assert!(matches!(visual("Dune (2024)"), Cow::Borrowed(_)));
    }

    #[test]
    fn the_shipped_arabic_face_draws_every_form() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pkg/fonts/subs/NotoSansArabic-Bold.ttf");
        let face = nj_base::fontcov::of_file(std::path::Path::new(path)).expect("Arabic face");
        for c in '\u{621}'..='\u{6cc}' {
            if let Some((first, n)) = forms(c) {
                for f in first..first + n {
                    assert!(face.contains(f), "U+{f:04X} for U+{:04X}", c as u32);
                }
            }
        }
        assert!((0xFEF5..=0xFEFC).all(|f| face.contains(f)));
    }
}
