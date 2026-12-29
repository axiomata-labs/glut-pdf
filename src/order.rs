//! Lines of a script read from the right. A PDF has the letters where they stand, from the left; here they come into the
//! order they are read.

/// Signs that belong to the number or the name right behind them, and right before them, where a space parts both from
/// the rest: they are read as they are seen.
const LEADING: &[char] = &['$', '€', '£', '#', '+', '-', '−', '@', '~'];
const TRAILING: &[char] = &['%', '$', '€', '£', '°', '#', '+', '/'];
const BRACKETS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('«', '»')];

/// Whether a letter belongs to a script read from the right.
pub fn is_from_right(letter: char) -> bool {
    matches!(letter, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}') && !letter.is_numeric()
}

/// Letters one after the other that are read the same way.
struct Part {
    from_right: bool,
    text: String,
}

/// `seen`, as it stands from the left, in the order it is read. Some files name a bracket as it looks, some as it is
/// read: `is_mirrored` says it is as it looks.
pub fn in_order(seen: &str, is_mirrored: bool) -> String {
    let Some(read) = read(seen) else {
        return seen.to_owned();
    };
    let write = |part: Part| match part.from_right && is_mirrored {
        true => part.text.chars().map(mirrored).collect(),
        false => part.text,
    };
    read.into_iter().map(write).collect()
}

/// Whether the brackets of `seen` are named as they look: then the closing one is read first. Below zero where they are
/// named as they are read, zero where it does not show.
pub fn votes_for_mirrored(seen: &str) -> i32 {
    let Some(read) = read(seen) else {
        return 0;
    };
    let mut brackets = read.iter().flat_map(|part| part.text.chars()).filter_map(opens);
    match (brackets.next(), brackets.next_back()) {
        (Some(false), Some(true)) => 1,
        (Some(true), Some(false)) => -1,
        _ => 0,
    }
}

/// The parts of `seen` as they are read; `None` where nothing of it is read from the right.
fn read(seen: &str) -> Option<Vec<Part>> {
    let count = |is: fn(char) -> bool| seen.chars().filter(|letter| is(*letter)).count();
    let from_right = count(is_from_right);
    if from_right == 0 {
        return None;
    }
    let is_whole = from_right >= count(|letter| letter.is_alphabetic() && !is_from_right(letter));
    let mut parts = parts(seen, is_whole);
    if is_whole {
        parts.reverse();
    }
    for part in parts.iter_mut().filter(|part| part.from_right) {
        part.text = part.text.chars().rev().collect();
    }
    Some(parts)
}

/// The parts of `seen` that are read one way. What is neither goes with the one before it, and its end with the line's
/// own way, which is from the right where `is_whole` says so.
fn parts(seen: &str, is_whole: bool) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for letter in seen.chars() {
        let way = if is_from_right(letter) {
            Some(true)
        } else {
            letter.is_alphanumeric().then_some(false)
        };
        match parts.last_mut() {
            Some(part) if way.is_none_or(|way| way == part.from_right) => part.text.push(letter),
            before => {
                let mut text = String::new();
                if way == Some(false)
                    && let Some(before) = before
                {
                    text = touching(&mut before.text);
                }
                text.push(letter);
                parts.push(Part {
                    from_right: way.unwrap_or(is_whole),
                    text,
                });
            }
        }
    }
    for at in 0..parts.len() {
        let is_last = at + 1 == parts.len();
        let part = &mut parts[at];
        if part.from_right == is_whole {
            continue;
        }
        let rest = part.text.split_off(own_end(part, is_last));
        // The bracket before a number such as (03) 555 is its own.
        let is_open = part.text.matches(')').count() > part.text.matches('(').count();
        if is_open && at > 0 && parts[at - 1].text.ends_with('(') {
            parts[at - 1].text.pop();
            parts[at].text.insert(0, '(');
        }
        match parts.get_mut(at + 1) {
            Some(next) => next.text.insert_str(0, &rest),
            None => parts.push(Part {
                from_right: is_whole,
                text: rest,
            }),
        }
    }
    parts
}

/// Where `part` ends and the signs begin that are read the line's way.
fn own_end(part: &Part, is_last: bool) -> usize {
    let bare = part.text.trim_end_matches(|letter: char| !letter.is_alphanumeric());
    let signs = &part.text[bare.len()..];
    let further = signs.trim_start_matches(TRAILING);
    let is_free = further.starts_with(char::is_whitespace) || (further.is_empty() && is_last);
    if !part.from_right && is_free {
        part.text.len() - further.len()
    } else {
        bare.len()
    }
}

/// Takes the signs off the end of `before` that touch what follows, and nothing before them.
fn touching(before: &mut String) -> String {
    let end = before.trim_end_matches(LEADING).len();
    let is_free = before[..end].chars().next_back().is_none_or(char::is_whitespace);
    if is_free { before.split_off(end) } else { String::new() }
}

/// Whether a bracket opens; `None` of any other letter.
fn opens(letter: char) -> Option<bool> {
    BRACKETS.iter().find_map(|(open, close)| match letter {
        _ if letter == *open => Some(true),
        _ if letter == *close => Some(false),
        _ => None,
    })
}

fn mirrored(letter: char) -> char {
    let other = BRACKETS.iter().find_map(|(open, close)| match letter {
        _ if letter == *open => Some(*close),
        _ if letter == *close => Some(*open),
        _ => None,
    });
    other.unwrap_or(letter)
}
