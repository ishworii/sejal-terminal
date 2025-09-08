pub mod editor;
pub mod terminal;

use editor::Editor;
use std::env;

fn main() {
    let mut editor = Editor::new();
    if let Some(filename) = env::args().nth(1) {
        println!("opening filename:{:?}", filename);
        editor.open(&filename);
    }
    editor.run();
}
