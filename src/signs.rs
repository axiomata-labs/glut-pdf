//! What glyphs stand for, as it is written today.

use hayro::hayro_interpret::hayro_cmap::BfString;

/// The text of a glyph without ligatures, signs of a font's own and what nobody sees. White space is one space.
pub fn plain(text: &BfString) -> String {
    let mut letter = [0; 4];
    let text = match text {
        BfString::Char(one) => one.encode_utf8(&mut letter),
        BfString::String(some) => some.as_str(),
    };
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            'ﬀ' => out.push_str("ff"),
            'ﬁ' => out.push_str("fi"),
            'ﬂ' => out.push_str("fl"),
            'ﬃ' => out.push_str("ffi"),
            'ﬄ' => out.push_str("ffl"),
            'ﬅ' | 'ﬆ' => out.push_str("st"),
            '\u{ad}' => out.push('-'),
            // The bullets of the typeface Symbol, as Word writes them.
            '\u{f0b7}' => out.push('•'),
            '\u{f0a7}' => out.push('▪'),
            '\u{f0fc}' => out.push('✓'),
            '\u{e000}'..='\u{f8ff}' => {}
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' => {}
            '\u{e0000}'..='\u{e0fff}' => {}
            '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' => match arabic(letter) {
                Some(letters) => out.push_str(letters),
                None => out.push(letter),
            },
            _ if letter.is_whitespace() => out.push(' '),
            _ if letter.is_control() => {}
            _ => out.push(letter),
        }
    }
    out
}

/// The shapes of Arabic letters — alone, at a word's end, its beginning, within it — each run by its first code, with
/// the letter they are shapes of and how many there are.
const SHAPES: &[(u32, &str, u32)] = &[
    (0xfb56, "پ", 4),
    (0xfb66, "ٹ", 4),
    (0xfb7a, "چ", 4),
    (0xfb88, "ڈ", 2),
    (0xfb8a, "ژ", 2),
    (0xfb8c, "ڑ", 2),
    (0xfb8e, "ک", 4),
    (0xfb92, "گ", 4),
    (0xfbfc, "ی", 4),
    (0xfe70, "\u{64b}", 2),
    (0xfe72, "\u{64c}", 1),
    (0xfe74, "\u{64d}", 1),
    (0xfe76, "\u{64e}", 2),
    (0xfe78, "\u{64f}", 2),
    (0xfe7a, "\u{650}", 2),
    (0xfe7c, "\u{651}", 2),
    (0xfe7e, "\u{652}", 2),
    (0xfe80, "ء", 1),
    (0xfe81, "آ", 2),
    (0xfe83, "أ", 2),
    (0xfe85, "ؤ", 2),
    (0xfe87, "إ", 2),
    (0xfe89, "ئ", 4),
    (0xfe8d, "ا", 2),
    (0xfe8f, "ب", 4),
    (0xfe93, "ة", 2),
    (0xfe95, "ت", 4),
    (0xfe99, "ث", 4),
    (0xfe9d, "ج", 4),
    (0xfea1, "ح", 4),
    (0xfea5, "خ", 4),
    (0xfea9, "د", 2),
    (0xfeab, "ذ", 2),
    (0xfead, "ر", 2),
    (0xfeaf, "ز", 2),
    (0xfeb1, "س", 4),
    (0xfeb5, "ش", 4),
    (0xfeb9, "ص", 4),
    (0xfebd, "ض", 4),
    (0xfec1, "ط", 4),
    (0xfec5, "ظ", 4),
    (0xfec9, "ع", 4),
    (0xfecd, "غ", 4),
    (0xfed1, "ف", 4),
    (0xfed5, "ق", 4),
    (0xfed9, "ك", 4),
    (0xfedd, "ل", 4),
    (0xfee1, "م", 4),
    (0xfee5, "ن", 4),
    (0xfee9, "ه", 4),
    (0xfeed, "و", 2),
    (0xfeef, "ى", 2),
    (0xfef1, "ي", 4),
    (0xfef5, "لآ", 2),
    (0xfef7, "لأ", 2),
    (0xfef9, "لإ", 2),
    (0xfefb, "لا", 2),
];

/// The letter `shape` is a shape of.
fn arabic(shape: char) -> Option<&'static str> {
    let code = u32::from(shape);
    let run = SHAPES.partition_point(|(first, ..)| *first <= code).checked_sub(1)?;
    let (first, letter, count) = SHAPES[run];
    (code < first + count).then_some(letter)
}

/// Marks that are painted onto a letter: the sign some typefaces have for each, the mark itself, and the letters there
/// are with it, each behind the one it is made of.
const MARKS: &[(char, char, &str)] = &[
    ('`', '\u{300}', "aàeèiìoòuùAÀEÈIÌOÒUÙ"),
    ('´', '\u{301}', "aáeéiíoóuúyýcćlĺnńrŕsśzźAÁEÉIÍOÓUÚYÝCĆLĹNŃRŔSŚZŹ"),
    ('ˆ', '\u{302}', "aâeêiîoôuûAÂEÊIÎOÔUÛ"),
    ('˜', '\u{303}', "aãnñoõAÃNÑOÕ"),
    ('¯', '\u{304}', "aāeēiīoōuūAĀEĒIĪOŌUŪ"),
    ('˘', '\u{306}', "aăgğAĂGĞ"),
    ('˙', '\u{307}', "eėzżEĖIİZŻ"),
    ('¨', '\u{308}', "aäeëiïoöuüyÿAÄEËIÏOÖUÜYŸ"),
    ('˚', '\u{30a}', "aåuůAÅUŮ"),
    ('˝', '\u{30b}', "oőuűOŐUŰ"),
    ('ˇ', '\u{30c}', "cčdďeěnňrřsštťzžCČDĎEĚNŇRŘSŠTŤZŽ"),
    ('¸', '\u{327}', "cçsşCÇSŞ"),
    ('˛', '\u{328}', "aąeęAĄEĘ"),
];

/// Whether `text` is nothing but a mark that may belong onto a letter.
pub fn is_mark(text: &str) -> bool {
    let is_one = |letter: char| {
        MARKS.iter().any(|(sign, ..)| *sign == letter)
            || matches!(letter, '\u{300}'..='\u{36f}' | '\u{64b}'..='\u{65f}' | '\u{670}')
    };
    !text.is_empty() && text.chars().all(is_one)
}

/// `text`, whose last letter carries `marks`.
pub fn with(text: &str, marks: &str) -> String {
    let mut out = text.to_owned();
    for mark in marks.chars() {
        let known = MARKS.iter().find(|(sign, of, _)| [*sign, *of].contains(&mark));
        let Some((_, mark, made)) = known else {
            out.push(mark);
            continue;
        };
        // Under a mark an i has no dot.
        let last = out.pop().map(|last| if last == 'ı' { 'i' } else { last });
        let whole = last.and_then(|last| {
            let mut pairs = made.chars().step_by(2).zip(made.chars().skip(1).step_by(2));
            pairs.find(|(plain, _)| *plain == last).map(|(_, whole)| whole)
        });
        match whole {
            Some(whole) => out.push(whole),
            None => out.extend(last.into_iter().chain([*mark])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_of_a_letter_is_the_letter() {
        let read = |text: &str| plain(&BfString::String(text.to_owned()));
        assert_eq!(
            read("\u{fe8d}\u{fedf}\u{fecc}\u{feae}\u{fe91}\u{fef4}\u{fe94}"),
            "العربية"
        );
        assert_eq!(read("\u{fefb} \u{fb58}\u{fe76} \u{fdf2} ﬁ"), "لا پ\u{64e} \u{fdf2} fi");
        assert!(SHAPES.is_sorted_by_key(|(first, ..)| *first));
    }

    #[test]
    fn a_mark_and_its_letter_are_one() {
        assert_eq!(
            (with("u", "¨"), with("ı", "´"), with("fi", "\u{308}")),
            ("ü".into(), "í".into(), "fï".into())
        );
        assert_eq!(
            (with("x", "¨"), with("ب", "\u{64e}")),
            ("x\u{308}".into(), "ب\u{64e}".into())
        );
        assert!(is_mark("¨") && is_mark("\u{651}\u{64e}") && !is_mark("") && !is_mark("'") && !is_mark("a\u{301}"));
        assert!(MARKS.iter().all(|(_, _, made)| made.chars().count().is_multiple_of(2)));
    }
}
