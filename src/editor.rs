use crate::terminal::Terminal;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::{fs, io};

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Buffer {
    content: String,
}

#[derive(Debug, Default)]
pub struct Row {
    text: String,
}

pub struct Editor {
    should_quit: bool,
    terminal: Terminal,
    cursor_x: u16,
    cursor_y: u16,
    rows: Vec<Row>,
    filename: Option<String>,
}

impl Buffer {
    pub fn new() -> Self {
        Self {
            content: String::new(),
        }
    }

    pub fn push_str(&mut self, s: &str) {
        self.content.push_str(s);
    }
}

impl Editor {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            terminal: Terminal::new().expect("Failed to initialize terminal"),
            cursor_x: 0,
            cursor_y: 0,
            rows: Vec::new(),
            filename: None,
        }
    }

    pub fn run(&mut self) {
        loop {
            //refresh the screen
            if self.refresh_screen().is_err() {
                break;
            }

            //process keypress
            if self.process_keypress().is_err() {
                break;
            }

            //check if we should quit
            if self.should_quit {
                break;
            }
        }
    }

    fn process_keypress(&mut self) -> Result<(), std::io::Error> {
        let key = self.terminal.read_key()?;
        match key {
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: KeyModifiers::CONTROL,
                .. // Ignore other fields like kind and state
            } => {
                self.should_quit = true;
            }
            KeyEvent { code: KeyCode::Up, .. }
            | KeyEvent { code: KeyCode::Down, .. }
            | KeyEvent { code: KeyCode::Left, .. }
            | KeyEvent { code: KeyCode::Right, .. } => {
                self.move_cursor(key.code);
            }
            KeyEvent { code: KeyCode::Enter, .. } => self.insert_newline(),
            KeyEvent { code: KeyCode::Backspace, .. } => self.delete_char(),
            KeyEvent { code: KeyCode::Char(c), .. } => self.insert_char(c),
            _ => (),
        }
        Ok(())
    }

    pub fn move_cursor(&mut self, key: KeyCode) {
        let (width, height) = self.terminal.size();
        match key {
            KeyCode::Up => {
                self.cursor_y = self.cursor_y.saturating_sub(1);
            }
            KeyCode::Down => {
                if self.cursor_y < height.saturating_sub(1) {
                    self.cursor_y = self.cursor_y.saturating_add(1);
                }
            }
            KeyCode::Left => {
                self.cursor_x = self.cursor_x.saturating_sub(1);
            }
            KeyCode::Right => {
                if self.cursor_x < width.saturating_sub(1) {
                    self.cursor_x = self.cursor_x.saturating_add(1);
                }
            }
            _ => (),
        }
    }

    pub fn refresh_screen(&self) -> Result<(), io::Error> {
        let mut buffer = Buffer::new();

        // Hide cursor, draw rows, and position the cursor at its logical position.
        buffer.push_str("\x1b[?25l"); // Hide cursor
        buffer.push_str("\x1b[H"); // Go to top-left
        self.draw_rows(&mut buffer);
        buffer.push_str(&format!(
            "\x1b[{};{}H",
            self.cursor_y + 1,
            self.cursor_x + 1
        )); // Position cursor
        buffer.push_str("\x1b[?25h"); // Show cursor

        // Write the buffer to the terminal.
        self.terminal.write_buffer(&buffer.content)
    }

    fn draw_rows(&self, buffer: &mut Buffer) {
        let (_width, height) = self.terminal.size();
        for screen_row in 0..height {
            if let Some(row) = self.rows.get(screen_row as usize) {
                buffer.push_str(&row.text);
            } else {
                buffer.push_str("~");
            }
            // Clear the rest of the line and add a newline.
            buffer.push_str("\x1b[K");
            buffer.push_str("\r\n");
        }
    }

    pub fn open(&mut self, filename: &str) {
        let contents = fs::read_to_string(filename).unwrap_or_default();
        self.filename = Some(filename.to_string());
        self.rows = contents
            .lines()
            .map(|line| Row {
                text: line.to_string(),
            })
            .collect();
        println!("{:?}", self.rows);
    }

    pub fn insert_newline(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;
        if y > self.rows.len() {
            return;
        }
        if y == self.rows.len() {
            self.rows.push(Row {
                text: String::new(),
            });
        } else {
            let current_line = &mut self.rows[y];
            let new_line_text = current_line.text.split_off(x);
            self.rows.insert(
                y + 1,
                Row {
                    text: new_line_text,
                },
            );
        }
        self.cursor_y += 1;
        self.cursor_x = 0;
    }

    fn insert_char(&mut self, c: char) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;

        // If the cursor is past the current number of rows...
        if y > self.rows.len() {
            // ...pad the rows with empty lines until we reach the cursor.
            for _ in self.rows.len()..y {
                self.rows.push(Row::default());
            }
        }

        if y == self.rows.len() {
            self.rows.push(Row::default());
        }
        self.rows[y].text.insert(x, c);
        self.cursor_x += 1;
    }

    pub fn delete_char(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;

        if y > self.rows.len() {
            return;
        }
        if x > 0 {
            self.rows[y].text.remove(x - 1);
            self.cursor_x -= 1;
        } else if y > 0 {
            let prev_line_len = self.rows[y - 1].text.len();
            let current_line = self.rows.remove(y);
            self.rows[y].text.push_str(&current_line.text);
            self.cursor_y -= 1;
            self.cursor_x = prev_line_len as u16;
        }
    }
}
