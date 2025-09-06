use std::io;
use std::io::stdout;
use crossterm::{event::{self,Event,KeyCode}, ExecutableCommand};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};

pub struct Terminal;

impl Terminal{
    pub fn new() -> io::Result<Self>{
        enable_raw_mode()?;
        stdout().execute(EnterAlternateScreen)?;
        Ok(Self)
    }

    pub fn read_key(&self) -> io::Result<KeyCode>{
        loop{
            if let Event::Key(key_event) = event::read()?{
                return Ok(key_event.code)
            }
        }
    }
}

impl Drop for Terminal{
    fn drop(&mut self) {
        stdout().execute(LeaveAlternateScreen).unwrap();
        disable_raw_mode().unwrap();
    }
}