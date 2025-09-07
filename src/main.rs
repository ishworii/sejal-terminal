pub mod editor;
pub mod terminal;

use editor::Editor;

fn main() {
    Editor::new().run();
}
