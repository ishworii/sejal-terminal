pub mod editor;
pub mod terminal;

use terminal::Terminal;
use crossterm::event::KeyCode;

fn main() {
    let terminal = Terminal::new().expect("Failed to initialize terminal");
    loop{
        match terminal.read_key(){
            Ok(KeyCode::Char('q')) => {break;}
            Ok(key) => {println!("{:?}",key);}
            Err(e) => {
                eprintln!("Error {}\r",e);
                break;
            }
        }
    }

}
