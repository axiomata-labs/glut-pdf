//! `pdf`, a plugin for Glut: reads PDF files for the model. [hayro](https://github.com/LaurenzV/hayro) takes the file
//! apart and paints its pages; what stands on a page where, this crate turns into words in the order they are read.
//!
//! Its rights are `read-pdf` and `pictures`: Glut hands it the bytes of a file and gets words and pictures back. It
//! keeps nothing from one call to the next.

mod effort;
pub mod file;
mod ground;
mod layout;
mod lines;
mod order;
mod page;
mod picture;
mod seen;
mod signs;
mod table;

// What talks to Glut builds for WebAssembly alone; the rest is tested on the machine that builds it.
#[cfg(target_arch = "wasm32")]
mod plugin;
