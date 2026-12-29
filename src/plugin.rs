//! What talks to Glut: what a PDF is, its words, a page as a picture — and a page of a few words about the plugin.

wit_bindgen::generate!({ path: "wit", world: "glut", generate_all });

use axiomata::plugin::settings;
use axiomata::plugin::ui::{Block, Event, Node, Page};
use exports::axiomata::plugin::page;
use exports::glut::plugin::hooks::{
    self, Document, Entry, Look, PartKind, Picture, Piece, Place, Stretch, Tool, Unreadable,
};

use crate::file::{self, File};

struct Plugin;

impl From<file::Unreadable> for Unreadable {
    fn from(why: file::Unreadable) -> Self {
        match why {
            file::Unreadable::Locked => Self::Locked,
            file::Unreadable::Broken(why) => Self::Broken(why.into()),
            file::Unreadable::Unknown(why) => Self::Unknown(why.into()),
        }
    }
}

/// The file in `bytes`. Glut hands this plugin nothing but PDFs, for it holds no other right.
fn open(kind: &str, bytes: Vec<u8>) -> Result<File, Unreadable> {
    if kind != "pdf" {
        return Err(Unreadable::Unknown("this plugin reads PDF files alone".into()));
    }
    Ok(File::open(bytes)?)
}

impl hooks::Guest for Plugin {
    /// It offers the model no tool.
    fn tools() -> Vec<Tool> {
        Vec::new()
    }

    fn call_tool(name: String, _: String) -> Result<String, String> {
        Err(format!("no tool {name}"))
    }

    fn draws() -> Vec<String> {
        Vec::new()
    }

    fn draw(language: String, _: String, _: Look) -> Result<String, String> {
        Err(format!("{language} is not drawn here"))
    }

    fn open_document(kind: String, bytes: Vec<u8>) -> Result<Document, Unreadable> {
        let about = open(&kind, bytes)?.about();
        let entry = |entry: file::Entry| Entry {
            name: entry.name,
            part: entry.page,
            level: entry.level,
        };
        Ok(Document {
            title: about.title,
            kind: PartKind::Page,
            parts: about.pages,
            contents: about.contents.into_iter().map(entry).collect(),
        })
    }

    fn read_document(kind: String, bytes: Vec<u8>, at: Place, last: u32, most: u32) -> Result<Stretch, Unreadable> {
        let read = open(&kind, bytes)?.read((at.part, at.after), last, most)?;
        let piece = |piece: file::Piece| Piece {
            part: piece.page,
            name: String::new(),
            text: piece.text,
            scanned: piece.scanned,
            drawn: piece.drawn,
            hidden: piece.hidden,
        };
        Ok(Stretch {
            pieces: read.pieces.into_iter().map(piece).collect(),
            next: read.next.map(|(part, after)| Place { part, after }),
        })
    }

    fn show_part(kind: String, bytes: Vec<u8>, part: u32, side: u32) -> Result<Picture, Unreadable> {
        let shown = open(&kind, bytes)?.show(part, side)?;
        Ok(Picture {
            width: shown.width,
            height: shown.height,
            points: shown.points,
        })
    }
}

impl page::Guest for Plugin {
    fn show() -> Page {
        let words = if settings::language().starts_with("de") {
            "Liest PDF-Dateien für das Modell, Seite für Seite, mit Spalten, Tabellen und dem Inhaltsverzeichnis. Eine \
             gescannte Seite kommt als Bild, wenn das Modell Bilder sieht. Es bekommt nur die Datei, um die es geht, \
             merkt sich nichts und erreicht kein Netz. Einzustellen gibt es hier nichts."
        } else {
            "Reads PDF files for the model, page by page, with columns, tables and the table of contents. A scanned \
             page comes as a picture where the model sees images. It gets the one file asked for, remembers nothing \
             and reaches no network. There is nothing to set here."
        };
        let text = Node {
            parent: None,
            block: Block::Text(words.into()),
        };
        Page { nodes: vec![text] }
    }

    fn handle(_: Event) -> Page {
        Self::show()
    }
}

export!(Plugin);
