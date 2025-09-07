use std::io::stdout;
use crossterm::event::KeyCode;
use crossterm::{cursor, ExecutableCommand};
use crate::terminal::Terminal;

const VERSION: &str = env!("CARGO_PKG_VERSION");


pub struct Editor{
    should_quit : bool,
    terminal : Terminal,
    cursor_x : u16,
    cursor_y : u16,
}

impl Editor{
    pub fn new() -> Self{
        Self{
            should_quit : false,
            terminal : Terminal::new().expect("Failed to initialize terminal"),
            cursor_x : 0,
            cursor_y : 0,
        }
    }

    pub fn run(&mut self) {
        loop{
            //refresh the screen
            self.refresh_screen();

            //process keypress
            if self.process_keypress().is_err(){
                break;
            }

            //check if we should quit
            if self.should_quit{
                break;
            }
        }
    }

    pub fn process_keypress(&mut self) -> Result<(),std::io::Error>{
        let key = self.terminal.read_key()?;
        if let KeyCode::Char('q') = key{
            self.should_quit = true;
        }
        Ok(())
    }

    pub fn move_cursor(&mut self,key:KeyCode){
        
    }

    pub fn refresh_screen(&self) {
        //hide cursor while drawing
        stdout().execute(cursor::Hide).unwrap();

        self.terminal.clear_screen();
        self.terminal.cursor_position(0,0);
        self.draw_rows();
        self.terminal.cursor_position(0,0);

        //show cursor after drawing
        stdout().execute(cursor::Show).unwrap();

        self.terminal.flush().unwrap();
    }

    pub fn draw_rows(&self){
        let (width, height) = self.terminal.size();
        for row in 0..height{
            print!("~");
            if row == height / 3 {
                let welcome = format!("Sejal editor --version{}",VERSION);
                let padding = (width.saturating_sub(welcome.len() as u16)) / 2;
                if padding > 0{
                    for _ in 0..padding-1{
                        print!(" ");
                    }
                }
                print!("{}",welcome);
            }
            //Ensure we print a new line at the end of each line except last one.
            if row < height - 1{
                print!("\r\n");
            }
        }
    }
}