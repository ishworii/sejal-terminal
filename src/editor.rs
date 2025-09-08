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
    status_message: String,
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
            status_message: String::new(),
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
            KeyEvent {
                code: KeyCode::Char('s'),
                modifiers: KeyModifiers::CONTROL,
                .. // Ignore other fields like kind and state
            } => {
                self.save();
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
        let (_width, height) = self.terminal.size();
        match key {
            KeyCode::Up => {
                self.cursor_y = self.cursor_y.saturating_sub(1);
                // Clamp cursor_x to the length of the current line
                if let Some(row) = self.rows.get(self.cursor_y as usize) {
                    self.cursor_x = self.cursor_x.min(row.text.len() as u16);
                }
            }
            KeyCode::Down => {
                // Reserve space for status line (height - 2 because we need one line for status)
                let max_text_row = height.saturating_sub(2);
                if self.cursor_y < max_text_row && (self.cursor_y as usize) < self.rows.len() {
                    self.cursor_y = self.cursor_y.saturating_add(1);
                    // Clamp cursor_x to the length of the current line
                    if let Some(row) = self.rows.get(self.cursor_y as usize) {
                        self.cursor_x = self.cursor_x.min(row.text.len() as u16);
                    }
                }
            }
            KeyCode::Left => {
                if self.cursor_x > 0 {
                    self.cursor_x -= 1;
                } else if self.cursor_y > 0 {
                    // Move to end of previous line
                    self.cursor_y -= 1;
                    if let Some(row) = self.rows.get(self.cursor_y as usize) {
                        self.cursor_x = row.text.len() as u16;
                    }
                }
            }
            KeyCode::Right => {
                let current_row = self.rows.get(self.cursor_y as usize);
                if let Some(row) = current_row {
                    if (self.cursor_x as usize) < row.text.len() {
                        self.cursor_x += 1;
                    } else if (self.cursor_y as usize) < self.rows.len().saturating_sub(1) {
                        // Move to beginning of next line
                        self.cursor_y += 1;
                        self.cursor_x = 0;
                    }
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
        // Reserve the last row for the status message
        let text_rows = height.saturating_sub(1);
        
        for screen_row in 0..text_rows {
            if screen_row > 0 {
                buffer.push_str("\r\n");
            }
            if let Some(row) = self.rows.get(screen_row as usize) {
                buffer.push_str(&row.text);
            } else {
                buffer.push_str("~");
            }
            // Clear the rest of the line
            buffer.push_str("\x1b[K");
        }
        
        // Draw status line
        buffer.push_str("\r\n");
        buffer.push_str("\x1b[7m"); // Invert colors for status line
        buffer.push_str(&self.status_message);
        buffer.push_str("\x1b[K"); // Clear rest of line
        buffer.push_str("\x1b[m"); // Reset colors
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
    }

    pub fn insert_newline(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;
        
        // If we're past the end of the document, pad with empty rows
        while y >= self.rows.len() {
            self.rows.push(Row {
                text: String::new(),
            });
        }
        
        // Get the current row and split it at the cursor position
        let current_row = &mut self.rows[y];
        let split_pos = x.min(current_row.text.len());
        let new_line_text = current_row.text.split_off(split_pos);
        
        // Insert the new row with the split text
        self.rows.insert(y + 1, Row {
            text: new_line_text,
        });
        
        // Move cursor to the beginning of the new line
        self.cursor_y += 1;
        self.cursor_x = 0;
    }

    fn insert_char(&mut self, c: char) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;

        // If the cursor is past the current number of rows...
        if y >= self.rows.len() {
            // ...pad the rows with empty lines until we reach the cursor.
            for _ in self.rows.len()..=y {
                self.rows.push(Row::default());
            }
        }

        let row = &mut self.rows[y];
        // Ensure the insertion position is valid
        let insert_pos = x.min(row.text.len());
        row.text.insert(insert_pos, c);
        self.cursor_x += 1;
    }

    pub fn delete_char(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;

        if y >= self.rows.len() {
            return;
        }
        
        if x > 0 && x <= self.rows[y].text.len() {
            self.rows[y].text.remove(x - 1);
            self.cursor_x -= 1;
        } else if y > 0 {
            let prev_line_len = self.rows[y - 1].text.len();
            let current_line = self.rows.remove(y);
            self.rows[y - 1].text.push_str(&current_line.text);
            self.cursor_y -= 1;
            self.cursor_x = prev_line_len as u16;
        }
    }

    pub fn save(&mut self) {
        if let Some(filename) = &self.filename {
            match self.save_to_file(filename) {
                Ok(bytes_written) => {
                    self.status_message = format!("{} bytes written to {}", bytes_written, filename);
                }
                Err(e) => {
                    self.status_message = format!("Error saving file: {}", e);
                }
            }
        } else {
            self.status_message = "No filename specified".to_string();
        }
    }

    fn save_to_file(&self, filename: &str) -> io::Result<usize> {
        let content = self.rows_to_string();
        fs::write(filename, &content)?;
        Ok(content.len())
    }

    fn rows_to_string(&self) -> String {
        self.rows
            .iter()
            .map(|row| row.text.as_str())
            .collect::<Vec<&str>>()
            .join("\n")
    }
}
