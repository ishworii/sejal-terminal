use crate::terminal::Terminal;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::{fs, io, time::Duration};

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Buffer {
    content: String,
}

#[derive(Debug, Default)]
pub struct Row {
    text: String,
    render: String,
}

pub struct Editor {
    should_quit: bool,
    terminal: Terminal,
    cursor_x: u16,
    cursor_y: u16,
    render_x: u16,
    row_offset: u16,
    col_offset: u16,
    rows: Vec<Row>,
    filename: Option<String>,
    status_message: String,
    status_time: std::time::Instant,
    dirty: bool,
    quit_times: u8,
    last_match: Option<usize>,
    search_direction: i32,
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
            render_x: 0,
            row_offset: 0,
            col_offset: 0,
            rows: Vec::new(),
            filename: None,
            status_message: String::from("HELP: Ctrl-S = save | Ctrl-Q = quit | Ctrl-F = find"),
            status_time: std::time::Instant::now(),
            dirty: false,
            quit_times: 3,
            last_match: None,
            search_direction: 1,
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
                if self.dirty && self.quit_times > 0 {
                    self.set_status_message(&format!(
                        "WARNING!!! File has unsaved changes. Press Ctrl-Q {} more times to quit.",
                        self.quit_times
                    ));
                    self.quit_times -= 1;
                    return Ok(());
                }
                self.should_quit = true;
            }
            KeyEvent {
                code: KeyCode::Char('s'),
                modifiers: KeyModifiers::CONTROL,
                .. // Ignore other fields like kind and state
            } => {
                self.save();
            }
            KeyEvent {
                code: KeyCode::Char('f'),
                modifiers: KeyModifiers::CONTROL,
                .. // Ignore other fields like kind and state
            } => {
                self.find();
            }
            KeyEvent { code: KeyCode::Up, .. }
            | KeyEvent { code: KeyCode::Down, .. }
            | KeyEvent { code: KeyCode::Left, .. }
            | KeyEvent { code: KeyCode::Right, .. } => {
                self.move_cursor(key.code);
            }
            KeyEvent { code: KeyCode::Enter, .. } => self.insert_newline(),
            KeyEvent { code: KeyCode::Tab, .. } => {
                for _ in 0..4 {
                    self.insert_char(' ');
                }
            }
            KeyEvent { code: KeyCode::Backspace, .. } => self.delete_char(),
            KeyEvent { code: KeyCode::Delete, .. } => {
                self.move_cursor(KeyCode::Right);
                self.delete_char();
            }
            KeyEvent { code: KeyCode::Home, .. } => self.cursor_x = 0,
            KeyEvent { code: KeyCode::End, .. } => {
                if (self.cursor_y as usize) < self.rows.len() {
                    self.cursor_x = self.rows[self.cursor_y as usize].text.len() as u16;
                }
            }
            KeyEvent { code: KeyCode::PageUp, .. } => {
                let (_, height) = self.terminal.size();
                let screen_rows = height.saturating_sub(2);
                self.cursor_y = self.row_offset;
                for _ in 0..screen_rows {
                    self.move_cursor(KeyCode::Up);
                }
            }
            KeyEvent { code: KeyCode::PageDown, .. } => {
                let (_, height) = self.terminal.size();
                let screen_rows = height.saturating_sub(2);
                self.cursor_y = self.row_offset + screen_rows.saturating_sub(1);
                if (self.cursor_y as usize) > self.rows.len() {
                    self.cursor_y = self.rows.len() as u16;
                }
                for _ in 0..screen_rows {
                    self.move_cursor(KeyCode::Down);
                }
            }
            KeyEvent { code: KeyCode::Char(c), .. } => self.insert_char(c),
            _ => (),
        }
        
        self.quit_times = 3; // Reset quit times on any other keypress
        Ok(())
    }

    pub fn move_cursor(&mut self, key: KeyCode) {
        let (_width, _height) = self.terminal.size();
        match key {
            KeyCode::Up => {
                self.cursor_y = self.cursor_y.saturating_sub(1);
                // Clamp cursor_x to the length of the current line
                self.snap_cursor_to_line();
            }
            KeyCode::Down => {
                if (self.cursor_y as usize) < self.rows.len() {
                    self.cursor_y = self.cursor_y.saturating_add(1);
                }
                // Clamp cursor_x to the length of the current line
                self.snap_cursor_to_line();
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

    pub fn refresh_screen(&mut self) -> Result<(), io::Error> {
        self.scroll();
        
        let mut buffer = Buffer::new();

        // Hide cursor, draw rows, and position the cursor at its logical position.
        buffer.push_str("\x1b[?25l"); // Hide cursor
        buffer.push_str("\x1b[H"); // Go to top-left
        self.draw_rows(&mut buffer);
        self.draw_status_bar(&mut buffer);
        self.draw_message_bar(&mut buffer);
        
        // Position cursor relative to scroll offset
        buffer.push_str(&format!(
            "\x1b[{};{}H",
            (self.cursor_y - self.row_offset) + 1,
            (self.render_x - self.col_offset) + 1
        )); // Position cursor
        buffer.push_str("\x1b[?25h"); // Show cursor

        // Write the buffer to the terminal.
        self.terminal.write_buffer(&buffer.content)
    }
    
    fn scroll(&mut self) {
        self.render_x = 0;
        if (self.cursor_y as usize) < self.rows.len() {
            self.render_x = self.cx_to_rx(self.cursor_y as usize, self.cursor_x as usize) as u16;
        }
        
        let (_, height) = self.terminal.size();
        let screen_rows = height.saturating_sub(2); // Reserve space for status and message bars
        
        // Vertical scrolling
        if self.cursor_y < self.row_offset {
            self.row_offset = self.cursor_y;
        }
        if self.cursor_y >= self.row_offset + screen_rows {
            self.row_offset = self.cursor_y - screen_rows + 1;
        }
        
        // Horizontal scrolling
        let (width, _) = self.terminal.size();
        if self.render_x < self.col_offset {
            self.col_offset = self.render_x;
        }
        if self.render_x >= self.col_offset + width {
            self.col_offset = self.render_x - width + 1;
        }
    }
    
    fn cx_to_rx(&self, row: usize, cx: usize) -> usize {
        let mut rx = 0;
        if row < self.rows.len() {
            let row_text = &self.rows[row].text;
            for (i, ch) in row_text.chars().enumerate() {
                if i >= cx { break; }
                if ch == '\t' {
                    rx += 4 - (rx % 4);
                } else {
                    rx += 1;
                }
            }
        }
        rx
    }
    
    fn rx_to_cx(&self, row: usize, rx: usize) -> usize {
        let mut cur_rx = 0;
        let mut cx = 0;
        if row < self.rows.len() {
            let row_text = &self.rows[row].text;
            for ch in row_text.chars() {
                if cur_rx >= rx { break; }
                if ch == '\t' {
                    cur_rx += 4 - (cur_rx % 4);
                } else {
                    cur_rx += 1;
                }
                cx += 1;
            }
        }
        cx
    }
    
    fn snap_cursor_to_line(&mut self) {
        if let Some(row) = self.rows.get(self.cursor_y as usize) {
            self.cursor_x = self.cursor_x.min(row.text.len() as u16);
        }
    }

    fn draw_rows(&self, buffer: &mut Buffer) {
        let (width, height) = self.terminal.size();
        let screen_rows = height.saturating_sub(2); // Reserve space for status and message bars
        
        for y in 0..screen_rows {
            let file_row = (y + self.row_offset) as usize;
            
            if y > 0 {
                buffer.push_str("\r\n");
            }
            
            if file_row >= self.rows.len() {
                if self.rows.is_empty() && y == screen_rows / 3 {
                    // Welcome message
                    let welcome = format!("Kilo editor -- version {}", VERSION);
                    let welcome_len = welcome.len().min(width as usize);
                    let padding = (width as usize).saturating_sub(welcome_len) / 2;
                    
                    if padding > 0 {
                        buffer.push_str("~");
                        for _ in 1..padding {
                            buffer.push_str(" ");
                        }
                    }
                    buffer.push_str(&welcome[..welcome_len]);
                } else {
                    buffer.push_str("~");
                }
            } else {
                let row = &self.rows[file_row];
                let len = if (self.col_offset as usize) < row.render.len() {
                    let end = (self.col_offset as usize + width as usize).min(row.render.len());
                    end - self.col_offset as usize
                } else {
                    0
                };
                
                if len > 0 {
                    let start = self.col_offset as usize;
                    let end = start + len;
                    buffer.push_str(&row.render[start..end]);
                }
            }
            
            buffer.push_str("\x1b[K"); // Clear rest of line
        }
    }
    
    fn draw_status_bar(&self, buffer: &mut Buffer) {
        buffer.push_str("\r\n");
        buffer.push_str("\x1b[7m"); // Invert colors
        
        let (width, _) = self.terminal.size();
        let filename = self.filename.as_deref().unwrap_or("[No Name]");
        let modified = if self.dirty { " (modified)" } else { "" };
        let left_status = format!("{:.20} - {} lines{}", filename, self.rows.len(), modified);
        let right_status = format!("{}/{}", self.cursor_y + 1, self.rows.len());
        
        let left_len = left_status.len().min(width as usize);
        buffer.push_str(&left_status[..left_len]);
        
        let remaining_width = (width as usize).saturating_sub(left_len);
        if remaining_width >= right_status.len() {
            let padding = remaining_width - right_status.len();
            for _ in 0..padding {
                buffer.push_str(" ");
            }
            buffer.push_str(&right_status);
        } else {
            for _ in 0..remaining_width {
                buffer.push_str(" ");
            }
        }
        
        buffer.push_str("\x1b[m"); // Reset colors
    }
    
    fn draw_message_bar(&self, buffer: &mut Buffer) {
        buffer.push_str("\r\n");
        buffer.push_str("\x1b[K"); // Clear line
        
        let (width, _) = self.terminal.size();
        if self.status_time.elapsed() < Duration::from_secs(5) {
            let msg_len = self.status_message.len().min(width as usize);
            buffer.push_str(&self.status_message[..msg_len]);
        }
    }

    pub fn open(&mut self, filename: &str) {
        let contents = fs::read_to_string(filename).unwrap_or_default();
        self.filename = Some(filename.to_string());
        self.rows = contents
            .lines()
            .map(|line| {
                let mut row = Row {
                    text: line.to_string(),
                    render: String::new(),
                };
                Self::update_row(&mut row);
                row
            })
            .collect();
        self.dirty = false;
    }

    pub fn insert_newline(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;
        
        // If we're past the end of the document, pad with empty rows
        while y >= self.rows.len() {
            self.rows.push(Row {
                text: String::new(),
                render: String::new(),
            });
        }
        
        // Get the current row and split it at the cursor position
        let current_row = &mut self.rows[y];
        let split_pos = x.min(current_row.text.len());
        let new_line_text = current_row.text.split_off(split_pos);
        
        // Insert the new row with the split text
        let mut new_row = Row {
            text: new_line_text,
            render: String::new(),
        };
        Self::update_row(&mut new_row);
        self.rows.insert(y + 1, new_row);
        
        // Update the current row's render
        Self::update_row(&mut self.rows[y]);
        
        // Move cursor to the beginning of the new line
        self.cursor_y += 1;
        self.cursor_x = 0;
        self.dirty = true;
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
        Self::update_row(row);
        self.cursor_x += 1;
        self.dirty = true;
    }

    pub fn delete_char(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;

        if y >= self.rows.len() {
            return;
        }
        
        if x > 0 && x <= self.rows[y].text.len() {
            self.rows[y].text.remove(x - 1);
            Self::update_row(&mut self.rows[y]);
            self.cursor_x -= 1;
            self.dirty = true;
        } else if y > 0 {
            let prev_line_len = self.rows[y - 1].text.len();
            let current_line = self.rows.remove(y);
            self.rows[y - 1].text.push_str(&current_line.text);
            Self::update_row(&mut self.rows[y - 1]);
            self.cursor_y -= 1;
            self.cursor_x = prev_line_len as u16;
            self.dirty = true;
        }
    }

    pub fn save(&mut self) {
        if let Some(filename) = &self.filename {
            match self.save_to_file(filename) {
                Ok(bytes_written) => {
                    self.set_status_message(&format!("{} bytes written to disk", bytes_written));
                    self.dirty = false;
                }
                Err(e) => {
                    self.set_status_message(&format!("Can't save! I/O error: {}", e));
                }
            }
        } else {
            self.set_status_message("No filename specified");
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
    
    fn set_status_message(&mut self, message: &str) {
        self.status_message = message.to_string();
        self.status_time = std::time::Instant::now();
    }
    
    fn update_row(row: &mut Row) {
        let mut render = String::new();
        for ch in row.text.chars() {
            if ch == '\t' {
                render.push(' ');
                while render.len() % 4 != 0 {
                    render.push(' ');
                }
            } else {
                render.push(ch);
            }
        }
        row.render = render;
    }
    
    fn find(&mut self) {
        let saved_cx = self.cursor_x;
        let saved_cy = self.cursor_y;
        let saved_col_offset = self.col_offset;
        let saved_row_offset = self.row_offset;
        
        let query = self.prompt_with_callback("Search: %s (Use ESC/Arrows/Enter)", |editor, query, key| {
            editor.find_callback(query, key);
        });
        
        if query.is_none() {
            // Search was cancelled, restore position
            self.cursor_x = saved_cx;
            self.cursor_y = saved_cy;
            self.col_offset = saved_col_offset;
            self.row_offset = saved_row_offset;
        }
    }
    
    fn find_callback(&mut self, query: &str, key: KeyCode) {
        use crossterm::event::KeyCode::*;
        
        if query.is_empty() {
            return;
        }
        
        match key {
            Enter | Esc => {
                self.last_match = None;
                self.search_direction = 1;
                return;
            }
            Right | Down => {
                self.search_direction = 1;
            }
            Left | Up => {
                self.search_direction = -1;
            }
            _ => {
                self.last_match = None;
                self.search_direction = 1;
            }
        }
        
        if self.last_match.is_none() {
            self.search_direction = 1;
        }
        
        let mut current = self.last_match.unwrap_or(0) as i32;
        
        for _ in 0..self.rows.len() {
            current += self.search_direction;
            if current < 0 {
                current = self.rows.len() as i32 - 1;
            } else if current >= self.rows.len() as i32 {
                current = 0;
            }
            
            if let Some(row) = self.rows.get(current as usize) {
                if let Some(match_pos) = row.render.find(query) {
                    self.last_match = Some(current as usize);
                    self.cursor_y = current as u16;
                    self.cursor_x = self.rx_to_cx(current as usize, match_pos) as u16;
                    self.row_offset = self.rows.len() as u16; // Force scroll to show match
                    break;
                }
            }
        }
    }
    
    fn prompt_with_callback<F>(&mut self, prompt: &str, mut callback: F) -> Option<String>
    where
        F: FnMut(&mut Self, &str, KeyCode),
    {
        let mut buffer = String::new();
        
        loop {
            self.set_status_message(&prompt.replace("%s", &buffer));
            if self.refresh_screen().is_err() {
                return None;
            }
            
            if let Ok(key_event) = self.terminal.read_key() {
                match key_event.code {
                    KeyCode::Delete | KeyCode::Backspace => {
                        if !buffer.is_empty() {
                            buffer.pop();
                        }
                    }
                    KeyCode::Esc => {
                        callback(self, &buffer, KeyCode::Esc);
                        self.set_status_message("");
                        return None;
                    }
                    KeyCode::Enter => {
                        if !buffer.is_empty() {
                            callback(self, &buffer, KeyCode::Enter);
                            self.set_status_message("");
                            return Some(buffer);
                        }
                    }
                    KeyCode::Char(c) => {
                        if !c.is_control() {
                            buffer.push(c);
                        }
                    }
                    key => {
                        // Pass arrow keys and other keys to callback
                        callback(self, &buffer, key);
                    }
                }
                
                callback(self, &buffer, key_event.code);
            }
        }
    }
}
