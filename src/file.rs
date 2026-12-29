//! A PDF file: what it is, the words of its pages, a page as a picture.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use hayro::RenderCache;
use hayro::hayro_syntax::object::{Array, Dict, MaybeRef, Name, ObjRef, Object, ObjectIdentifier, String as Words};
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};

use crate::{layout, page, picture};

/// The most entries of a table of contents Glut takes.
const MOST_ENTRIES: usize = 500;
/// The most names of places looked through for where an entry leads.
const MOST_NAMES: usize = 50_000;
/// The most bytes of a title or an entry that are read: Glut shows a line of it.
const MOST_NAME: usize = 1024;
/// How long pages are read in one go: Glut ends a call after two seconds, and asks on where one stopped by itself.
const MOST_TIME: Duration = Duration::from_millis(500);

/// Why a file cannot be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// It asks for a password.
    Locked,
    Broken(&'static str),
    /// Sound, but of a sort this plugin does not read.
    Unknown(&'static str),
}

/// An entry of the file's own table of contents.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// From one, as every page here.
    pub page: u32,
    pub level: u8,
}

/// What a file is.
pub struct About {
    pub title: String,
    pub pages: u32,
    pub contents: Vec<Entry>,
}

/// The words of a page, or a part of them.
#[derive(Debug)]
pub struct Piece {
    pub page: u32,
    pub text: String,
    /// Hardly any words, and it shows something.
    pub scanned: bool,
    /// Words, and it shows something they do not tell.
    pub drawn: bool,
    /// Characters nobody sees on the page, all of them, where the text is but a part of it too.
    pub hidden: u32,
}

/// Pages one after the other, and where it goes on: a page, and how many of its characters were read.
#[derive(Debug)]
pub struct Stretch {
    pub pieces: Vec<Piece>,
    pub next: Option<(u32, u32)>,
}

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Three bytes a point, rows from the top.
    pub points: Vec<u8>,
}

pub struct File(Pdf);

impl File {
    /// # Errors
    ///
    /// Why it cannot be read.
    pub fn open(bytes: Vec<u8>) -> Result<Self, Unreadable> {
        let pdf = Pdf::new(bytes).map_err(|why| match why {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Unreadable::Locked,
            LoadPdfError::Decryption(_) => Unreadable::Unknown("it is encrypted in a way this plugin does not know"),
            LoadPdfError::Invalid => Unreadable::Broken("it is damaged, or no PDF"),
        })?;
        if pdf.pages().is_empty() {
            return Err(Unreadable::Broken("it has no pages"));
        }
        Ok(Self(pdf))
    }

    pub fn about(&self) -> About {
        let title = self.0.metadata().title.as_deref().map(words).unwrap_or_default();
        About {
            title,
            pages: self.pages(),
            contents: self.contents(),
        }
    }

    fn pages(&self) -> u32 {
        u32::try_from(self.0.pages().len()).unwrap_or(u32::MAX)
    }

    /// The words from `at` — a page and how many of its characters were read — to the end of the page `last`: whole
    /// pages while they fit into `most` characters, a page alone cut where it does not.
    ///
    /// # Errors
    ///
    /// Where there is no such page.
    pub fn read(&self, at: (u32, u32), last: u32, most: u32) -> Result<Stretch, Unreadable> {
        let pages = self.pages();
        if at.0 == 0 || at.0 > pages {
            return Err(Unreadable::Broken("it has no such page"));
        }
        let (last, most) = (last.clamp(at.0, pages), most.max(1) as usize);
        let began = Instant::now();
        let reader = page::Reader::new(&self.0);
        let mut pieces: Vec<Piece> = Vec::new();
        let mut left = most;
        for number in at.0..=last {
            if !pieces.is_empty() && began.elapsed() > MOST_TIME {
                return Ok(Stretch {
                    pieces,
                    next: Some((number, 0)),
                });
            }
            let after = if number == at.0 { at.1 as usize } else { 0 };
            let read = reader.page(number as usize - 1);
            let laid = layout::text(read);
            let rest = laid
                .text
                .char_indices()
                .nth(after)
                .map_or("", |(from, _)| &laid.text[from..]);
            let long = rest.chars().count();
            let mut piece = Piece {
                page: number,
                text: String::new(),
                scanned: laid.scanned,
                drawn: laid.drawn,
                hidden: laid.hidden,
            };
            if long > left {
                if !pieces.is_empty() {
                    return Ok(Stretch {
                        pieces,
                        next: Some((number, 0)),
                    });
                }
                piece.text = layout::beginning(rest, left).to_owned();
                let read = after + piece.text.chars().count();
                pieces.push(piece);
                return Ok(Stretch {
                    pieces,
                    next: Some((number, u32::try_from(read).unwrap_or(u32::MAX))),
                });
            }
            piece.text = rest.to_owned();
            left -= long;
            pieces.push(piece);
        }
        let next = (last < pages).then_some((last + 1, 0));
        Ok(Stretch { pieces, next })
    }

    /// The page as a picture whose longer side has `side` points.
    ///
    /// # Errors
    ///
    /// Where there is no such page.
    pub fn show(&self, page: u32, side: u32) -> Result<Picture, Unreadable> {
        let page = (page as usize).checked_sub(1).and_then(|page| self.0.pages().get(page));
        let page = page.ok_or(Unreadable::Broken("it has no such page"))?;
        Ok(picture::of(page, side, &RenderCache::new()))
    }

    /// The file's own table of contents. One entry leads to nothing where its page is not to be found; it stands by the
    /// page of the one before it, for its words still tell what is there.
    fn contents(&self) -> Vec<Entry> {
        let xref = self.0.xref();
        let Some(root) = xref.get::<Dict<'_>>(xref.root_id()) else {
            return Vec::new();
        };
        let Some(outlines) = root.get::<Dict<'_>>(b"Outlines") else {
            return Vec::new();
        };
        let places = Places::new(&self.0, &root);
        let mut found: Vec<Entry> = Vec::new();
        let mut seen = HashSet::new();
        // What comes after an entry waits until all below it is told.
        let mut waiting: Vec<(Dict<'_>, u8)> = outlines.get(b"First").map(|first| (first, 1)).into_iter().collect();
        while let Some((entry, level)) = waiting.pop() {
            if found.len() == MOST_ENTRIES || entry.obj_id().is_some_and(|id| !seen.insert(id)) {
                break;
            }
            if let Some(next) = entry.get::<Dict<'_>>(b"Next") {
                waiting.push((next, level));
            }
            if let Some(first) = entry.get::<Dict<'_>>(b"First") {
                waiting.push((first, level.saturating_add(1)));
            }
            let name = entry.get::<Words<'_>>(b"Title").map(|title| words(title.as_bytes()));
            let Some(name) = name.filter(|name| !name.is_empty()) else {
                continue;
            };
            let before = found.last().map_or(1, |entry| entry.page);
            let page = places.of(&entry).unwrap_or(before);
            found.push(Entry { name, page, level });
        }
        found
    }
}

/// Where the entries of a table of contents lead.
struct Places<'a> {
    pages: HashMap<ObjectIdentifier, u32>,
    named: HashMap<Vec<u8>, Array<'a>>,
}

impl<'a> Places<'a> {
    fn new(pdf: &'a Pdf, root: &Dict<'a>) -> Self {
        let ids = pdf.pages().iter().zip(1..);
        let pages = ids.filter_map(|(page, number)| Some((page.raw().obj_id()?, number)));
        let mut places = Self {
            pages: pages.collect(),
            named: HashMap::new(),
        };
        if let Some(old) = root.get::<Dict<'_>>(b"Dests") {
            for (name, _) in old.entries().take(MOST_NAMES) {
                if let Some(place) = old.get::<Object<'_>>(name.clone()).and_then(place) {
                    places.named.insert(name.to_vec(), place);
                }
            }
        }
        let names = root.get::<Dict<'_>>(b"Names");
        let mut waiting: Vec<Dict<'_>> = names.and_then(|names| names.get(b"Dests")).into_iter().collect();
        let mut seen = HashSet::new();
        while let Some(node) = waiting.pop() {
            if places.named.len() > MOST_NAMES || node.obj_id().is_some_and(|id| !seen.insert(id)) {
                break;
            }
            if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
                waiting.extend(kids.filter_iter::<Dict<'_>>());
            }
            let Some(names) = node.get::<Array<'_>>(b"Names") else {
                continue;
            };
            let mut pairs = names.iter::<Object<'_>>();
            while let (Some(name), Some(to)) = (pairs.next(), pairs.next()) {
                if let (Some(name), Some(place)) = (name.into_string(), place(to)) {
                    places.named.insert(name.as_bytes().to_vec(), place);
                }
            }
        }
        places
    }

    /// The page `entry` leads to.
    fn of(&self, entry: &Dict<'a>) -> Option<u32> {
        let to = entry.get::<Object<'_>>(b"Dest").or_else(|| {
            let action = entry.get::<Dict<'_>>(b"A")?;
            let goes = action
                .get::<Name<'_>>(b"S")
                .is_some_and(|name| name.as_ref() == b"GoTo");
            goes.then(|| action.get::<Object<'_>>(b"D")).flatten()
        })?;
        match to {
            Object::Array(place) => self.page(&place),
            Object::String(name) => self.page(self.named.get(name.as_bytes())?),
            Object::Name(name) => self.page(self.named.get(name.as_ref())?),
            _ => None,
        }
    }

    fn page(&self, place: &Array<'a>) -> Option<u32> {
        match place.raw_iter().next()? {
            MaybeRef::Ref(page) => self.pages.get(&id(page)).copied(),
            // Some name the page by its number, from zero.
            MaybeRef::NotRef(page) => u32::try_from(page.into_i32()?).ok()?.checked_add(1),
        }
        .filter(|page| *page as usize <= self.pages.len())
    }
}

fn id(page: ObjRef) -> ObjectIdentifier {
    ObjectIdentifier::new(page.obj_number, page.gen_number)
}

/// A place itself, or in the dictionary some files put it in.
fn place(to: Object<'_>) -> Option<Array<'_>> {
    match to {
        Object::Array(place) => Some(place),
        Object::Dict(dict) => dict.get(b"D"),
        _ => None,
    }
}

/// A text of the file's own — a title, an entry — in one line.
fn words(bytes: &[u8]) -> String {
    let bytes = &bytes[..bytes.len().min(MOST_NAME)];
    let text: String = match bytes {
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        // Files that keep to no rule write UTF-8 here; one in the old encoding is hardly ever sound UTF-8.
        _ => match str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            // Cut within its last letter.
            Err(why) if why.error_len().is_none() => String::from_utf8_lossy(&bytes[..why.valid_up_to()]).into_owned(),
            Err(_) => bytes.iter().map(|byte| old_letter(*byte)).collect(),
        },
    };
    text.split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn wide(bytes: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks().0.iter().map(|pair| read(*pair));
    char::decode_utf16(units)
        .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// A byte in PDF's own encoding of old, which is Latin-1 but for these.
fn old_letter(byte: u8) -> char {
    const FROM: u8 = 0x80;
    const OTHERS: [char; 33] = [
        '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™', 'ﬁ', 'ﬂ', 'Ł',
        'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', ' ', '€',
    ];
    let other = byte.checked_sub(FROM).and_then(|at| OTHERS.get(usize::from(at)));
    other.copied().unwrap_or(char::from(byte))
}
