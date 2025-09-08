use crossterm::terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{
    cursor, event::{self, Event, KeyEvent},
    ExecutableCommand,
};
use std::io;
use std::io::{stdout, Write};

pub struct Terminal {
    size: (u16, u16),
}

impl Terminal {
    pub fn new() -> io::Result<Self> {
        let size = terminal::size()?;
        enable_raw_mode()?;
        stdout().execute(EnterAlternateScreen)?;
        Ok(Self { size })
    }

    pub fn size(&self) -> (u16, u16) {
        self.size
    }

    pub fn clear_screen(&self) {
        stdout().execute(Clear(ClearType::All)).unwrap();
    }

    pub fn cursor_position(&self, col: u16, row: u16) {
        stdout().execute(cursor::MoveTo(col, row)).unwrap();
    }

    pub fn flush(&self) -> io::Result<()> {
        stdout().flush()
    }

    pub fn read_key(&self) -> io::Result<KeyEvent> {
        loop {
            if let Event::Key(key_event) = event::read()? {
                // Return the whole event
                return Ok(key_event);
            }
        }
    }
    pub fn write_buffer(&self, content: &str) -> std::io::Result<()> {
        print!("{}", content);
        self.flush()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        stdout().execute(LeaveAlternateScreen).unwrap();
        disable_raw_mode().unwrap();
    }
}

fn enable_raw_mode() -> io::Result<()> {
    terminal::enable_raw_mode()
}

fn disable_raw_mode() -> io::Result<()> {
    terminal::disable_raw_mode()
}
