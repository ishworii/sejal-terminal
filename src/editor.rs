use crate::terminal::Terminal;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::{fs, io, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq)]
enum VimMode {
    Normal,
    Insert,
    Command,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum HighlightType {
    Normal = 0,
    Comment,
    MlComment,
    Keyword1,
    Keyword2,
    String,
    Number,
    Match,
}

#[derive(Debug, Clone)]
struct SyntaxHighlight {
    file_type: String,
    file_match: Vec<String>,
    keywords: Vec<String>,
    singleline_comment_start: Option<String>,
    multiline_comment_start: Option<String>,
    multiline_comment_end: Option<String>,
    flags: u8,
}

const HL_HIGHLIGHT_NUMBERS: u8 = 1 << 0;
const HL_HIGHLIGHT_STRINGS: u8 = 1 << 1;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Buffer {
    content: String,
}

#[derive(Debug)]
pub struct Row {
    idx: usize,
    text: String,
    render: String,
    hl: Vec<HighlightType>,
    hl_open_comment: bool,
}

impl Default for Row {
    fn default() -> Self {
        Self {
            idx: 0,
            text: String::new(),
            render: String::new(),
            hl: Vec::new(),
            hl_open_comment: false,
        }
    }
}

pub struct Editor {
    should_quit: bool,
    terminal: Terminal,
    cursor_x: u16,
    cursor_y: u16,
    render_x: usize,
    row_offset: u16,
    col_offset: u16,
    rows: Vec<Row>,
    filename: Option<String>,
    status_message: String,
    vim_mode: VimMode,
    command_buffer: String,
    status_time: std::time::Instant,
    dirty: bool,
    last_match: Option<usize>,
    search_direction: i32,
    syntax: Option<SyntaxHighlight>,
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
            status_message: String::from("HELP: :w = save | :q = quit | Ctrl-F = find"),
            vim_mode: VimMode::Normal,
            command_buffer: String::new(),
            status_time: std::time::Instant::now(),
            dirty: false,
            last_match: None,
            search_direction: 1,
            syntax: None,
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
        
        match self.vim_mode {
            VimMode::Normal => self.process_normal_mode(key),
            VimMode::Insert => self.process_insert_mode(key),
            VimMode::Command => self.process_command_mode(key),
        }?;
        
        Ok(())
    }

    fn process_normal_mode(&mut self, key: KeyEvent) -> Result<(), std::io::Error> {
        match key {
            KeyEvent {
                code: KeyCode::Char('f'),
                modifiers: KeyModifiers::CONTROL,
                ..
            } => {
                self.find();
            }
            // Vim mode switching
            KeyEvent { code: KeyCode::Char('i'), .. } => {
                self.vim_mode = VimMode::Insert;
            }
            // Command mode
            KeyEvent { code: KeyCode::Char(':'), .. } => {
                self.vim_mode = VimMode::Command;
                self.command_buffer.clear();
                self.command_buffer.push(':');
            }
            // Vim navigation (hjkl)
            KeyEvent { code: KeyCode::Char('h'), .. } => self.move_cursor(KeyCode::Left),
            KeyEvent { code: KeyCode::Char('j'), .. } => self.move_cursor(KeyCode::Down),
            KeyEvent { code: KeyCode::Char('k'), .. } => self.move_cursor(KeyCode::Up),
            KeyEvent { code: KeyCode::Char('l'), .. } => self.move_cursor(KeyCode::Right),
            // Arrow keys still work in normal mode
            KeyEvent { code: KeyCode::Up, .. }
            | KeyEvent { code: KeyCode::Down, .. }
            | KeyEvent { code: KeyCode::Left, .. }
            | KeyEvent { code: KeyCode::Right, .. } => {
                self.move_cursor(key.code);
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
            _ => (),
        }
        Ok(())
    }

    fn process_insert_mode(&mut self, key: KeyEvent) -> Result<(), std::io::Error> {
        match key {
            KeyEvent { code: KeyCode::Esc, .. } => {
                self.vim_mode = VimMode::Normal;
            }
            KeyEvent {
                code: KeyCode::Char('f'),
                modifiers: KeyModifiers::CONTROL,
                ..
            } => {
                self.find();
            }
            // Movement keys work in insert mode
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
        Ok(())
    }

    fn process_command_mode(&mut self, key: KeyEvent) -> Result<(), std::io::Error> {
        match key {
            KeyEvent { code: KeyCode::Esc, .. } => {
                self.vim_mode = VimMode::Normal;
                self.command_buffer.clear();
            }
            KeyEvent { code: KeyCode::Enter, .. } => {
                self.execute_command();
                self.vim_mode = VimMode::Normal;
                self.command_buffer.clear();
            }
            KeyEvent { code: KeyCode::Backspace, .. } => {
                if self.command_buffer.len() > 1 { // Keep the ':'
                    self.command_buffer.pop();
                } else {
                    // If we backspace the ':', exit command mode
                    self.vim_mode = VimMode::Normal;
                    self.command_buffer.clear();
                }
            }
            KeyEvent { code: KeyCode::Char(c), .. } => {
                self.command_buffer.push(c);
            }
            _ => {}
        }
        Ok(())
    }

    fn execute_command(&mut self) {
        let command = &self.command_buffer[1..]; // Remove the ':'
        
        match command {
            "q" => {
                if self.dirty {
                    self.set_status_message("No write since last change. Use :q! to quit without saving.");
                } else {
                    self.should_quit = true;
                }
            }
            "q!" => {
                self.should_quit = true;
            }
            "w" => {
                self.save();
            }
            "wq" => {
                self.save();
                self.should_quit = true;
            }
            _ => {
                self.set_status_message(&format!("Unknown command: {}", command));
            }
        }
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
        
        // Position cursor relative to scroll offset, accounting for line numbers
        let line_num_width = self.get_line_number_width();
        let line_num_area_width = line_num_width + 1; // +1 for separator space
        buffer.push_str(&format!(
            "\x1b[{};{}H",
            (self.cursor_y - self.row_offset) + 1,
            (self.render_x - self.col_offset as usize) as u16 + 1 + line_num_area_width as u16
        )); // Position cursor
        buffer.push_str("\x1b[?25h"); // Show cursor

        // Write the buffer to the terminal.
        self.terminal.write_buffer(&buffer.content)
    }
    
    fn scroll(&mut self) {
        self.render_x = 0;
        if (self.cursor_y as usize) < self.rows.len() {
            self.render_x = self.cx_to_rx(self.cursor_y as usize, self.cursor_x as usize);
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
        
        // Horizontal scrolling, accounting for line number area
        let (width, _) = self.terminal.size();
        let line_num_width = self.get_line_number_width();
        let line_num_area_width = line_num_width + 1; // +1 for separator space
        let available_width = width.saturating_sub(line_num_area_width as u16);
        
        if self.render_x < self.col_offset as usize {
            self.col_offset = self.render_x as u16;
        }
        if self.render_x >= self.col_offset as usize + available_width as usize {
            self.col_offset = (self.render_x.saturating_sub(available_width as usize).saturating_add(1)) as u16;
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

    fn get_line_number_width(&self) -> usize {
        let total_lines = self.rows.len().max(1);
        total_lines.to_string().len()
    }
    
    fn draw_rows(&self, buffer: &mut Buffer) {
        let (width, height) = self.terminal.size();
        let screen_rows = height.saturating_sub(2); // Reserve space for status and message bars
        let line_num_width = self.get_line_number_width();
        let line_num_area_width = line_num_width + 1; // +1 for separator space
        
        for y in 0..screen_rows {
            let file_row = (y + self.row_offset) as usize;
            
            if y > 0 {
                buffer.push_str("\r\n");
            }
            
            // Draw line numbers first
            if file_row < self.rows.len() {
                let line_num = file_row + 1;
                let line_num_str = format!("{:width$} ", line_num, width = line_num_width);
                
                // Highlight current line number
                if file_row == self.cursor_y as usize {
                    buffer.push_str("\x1b[93m"); // Bright yellow for current line
                } else {
                    buffer.push_str("\x1b[90m"); // Dark gray for other lines
                }
                buffer.push_str(&line_num_str);
                buffer.push_str("\x1b[39m"); // Reset color
            } else {
                // Empty line numbers for lines beyond file content
                for _ in 0..line_num_area_width {
                    buffer.push_str(" ");
                }
            }
            
            if file_row >= self.rows.len() {
                if self.rows.is_empty() && y == screen_rows / 3 {
                    // Welcome message
                    let available_width = (width as usize).saturating_sub(line_num_area_width);
                    let welcome = format!("Sejal terminal -- version {}", VERSION);
                    let welcome_len = welcome.len().min(available_width);
                    let padding = available_width.saturating_sub(welcome_len) / 2;
                    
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
                let available_width = (width as usize).saturating_sub(line_num_area_width);
                let len = if (self.col_offset as usize) < row.render.len() {
                    let end = (self.col_offset as usize + available_width).min(row.render.len());
                    end - self.col_offset as usize
                } else {
                    0
                };
                
                if len > 0 {
                    let start = self.col_offset as usize;
                    let end = start + len;
                    let render_chars: Vec<char> = row.render.chars().collect();
                    let mut current_color = None::<u8>;
                    
                    for i in start..end {
                        if i < render_chars.len() {
                            let c = render_chars[i];
                            let hl = if i < row.hl.len() { row.hl[i] } else { HighlightType::Normal };
                            
                            if c.is_control() {
                                let sym = if (c as u8) <= 26 { (b'@' + c as u8) as char } else { '?' };
                                buffer.push_str("\x1b[7m"); // Invert
                                buffer.push_str(&sym.to_string());
                                buffer.push_str("\x1b[m"); // Reset
                                if let Some(color) = current_color {
                                    buffer.push_str(&format!("\x1b[{}m", color));
                                }
                            } else if hl == HighlightType::Normal {
                                if current_color.is_some() {
                                    buffer.push_str("\x1b[39m"); // Reset to default
                                    current_color = None;
                                }
                                buffer.push_str(&c.to_string());
                            } else {
                                let color = Self::syntax_to_color(hl);
                                if current_color != Some(color) {
                                    current_color = Some(color);
                                    buffer.push_str(&format!("\x1b[{}m", color));
                                }
                                buffer.push_str(&c.to_string());
                            }
                        }
                    }
                    buffer.push_str("\x1b[39m"); // Reset color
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
        let mode_str = match self.vim_mode {
            VimMode::Normal => "NORMAL",
            VimMode::Insert => "INSERT",
            VimMode::Command => "COMMAND",
        };
        let left_status = format!("{:.20} - {} lines{} | {}", filename, self.rows.len(), modified, mode_str);
        let file_type = self.syntax.as_ref().map(|s| s.file_type.as_str()).unwrap_or("no ft");
        let right_status = format!("{} | {}/{}", file_type, self.cursor_y + 1, self.rows.len());
        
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
        
        // Show command buffer in command mode
        if self.vim_mode == VimMode::Command && !self.command_buffer.is_empty() {
            let msg_len = self.command_buffer.len().min(width as usize);
            buffer.push_str(&self.command_buffer[..msg_len]);
        } else if self.status_time.elapsed() < Duration::from_secs(5) {
            let msg_len = self.status_message.len().min(width as usize);
            buffer.push_str(&self.status_message[..msg_len]);
        }
    }

    pub fn open(&mut self, filename: &str) {
        let contents = fs::read_to_string(filename).unwrap_or_default();
        self.filename = Some(filename.to_string());
        self.rows = contents
            .lines()
            .enumerate()
            .map(|(idx, line)| {
                let mut row = Row {
                    idx,
                    text: line.to_string(),
                    render: String::new(),
                    hl: Vec::new(),
                    hl_open_comment: false,
                };
                Self::update_row(&mut row);
                row
            })
            .collect();
        self.dirty = false;
        self.select_syntax_highlight();
    }

    pub fn insert_newline(&mut self) {
        let y = self.cursor_y as usize;
        let x = self.cursor_x as usize;
        
        // If we're past the end of the document, pad with empty rows
        while y >= self.rows.len() {
            let idx = self.rows.len();
            self.rows.push(Row {
                idx,
                text: String::new(),
                render: String::new(),
                hl: Vec::new(),
                hl_open_comment: false,
            });
        }
        
        // Get the current row and split it at the cursor position
        let current_row = &mut self.rows[y];
        let split_pos = x.min(current_row.text.len());
        let new_line_text = current_row.text.split_off(split_pos);
        
        // Insert the new row with the split text
        let mut new_row = Row {
            idx: y + 1,
            text: new_line_text,
            render: String::new(),
            hl: Vec::new(),
            hl_open_comment: false,
        };
        Self::update_row(&mut new_row);
        self.rows.insert(y + 1, new_row);
        
        // Update indices for rows after insertion
        for i in (y + 1)..self.rows.len() {
            self.rows[i].idx = i;
        }
        
        // Update the current row's render
        Self::update_row(&mut self.rows[y]);
        
        // Update syntax highlighting for affected rows
        self.update_syntax(y);
        self.update_syntax(y + 1);
        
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
        self.update_syntax(y);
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
            self.update_syntax(y);
            self.cursor_x -= 1;
            self.dirty = true;
        } else if y > 0 {
            let prev_line_len = self.rows[y - 1].text.len();
            let current_line = self.rows.remove(y);
            self.rows[y - 1].text.push_str(&current_line.text);
            
            // Update indices for rows after deletion
            for i in y..self.rows.len() {
                self.rows[i].idx = i;
            }
            
            Self::update_row(&mut self.rows[y - 1]);
            self.update_syntax(y - 1);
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
            // TODO: Implement save-as prompt functionality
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
        row.hl = vec![HighlightType::Normal; row.render.len()];
    }
    
    fn create_c_syntax() -> SyntaxHighlight {
        let keywords = vec![
            "switch", "if", "while", "for", "break", "continue", "return", "else",
            "struct", "union", "typedef", "static", "enum", "class", "case",
            "int|", "long|", "double|", "float|", "char|", "unsigned|", "signed|", "void|"
        ].iter().map(|s| s.to_string()).collect();
        
        SyntaxHighlight {
            file_type: "c".to_string(),
            file_match: vec![".c".to_string(), ".h".to_string(), ".cpp".to_string()],
            keywords,
            singleline_comment_start: Some("//".to_string()),
            multiline_comment_start: Some("/*".to_string()),
            multiline_comment_end: Some("*/".to_string()),
            flags: HL_HIGHLIGHT_NUMBERS | HL_HIGHLIGHT_STRINGS,
        }
    }
    
    fn create_rust_syntax() -> SyntaxHighlight {
        let keywords = vec![
            "as", "break", "const", "continue", "crate", "else", "enum", "extern", 
            "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", 
            "move", "mut", "pub", "ref", "return", "static", "struct", "super", 
            "trait", "true", "type", "unsafe", "use", "where", "while", "async", 
            "await", "dyn", "abstract", "become", "box", "do", "final", "macro", 
            "override", "priv", "typeof", "unsized", "virtual", "yield",
            "Self|", "self|", "i8|", "i16|", "i32|", "i64|", "i128|", "isize|",
            "u8|", "u16|", "u32|", "u64|", "u128|", "usize|", "f32|", "f64|",
            "bool|", "char|", "str|", "String|", "Vec|", "Option|", "Result|"
        ].iter().map(|s| s.to_string()).collect();
        
        SyntaxHighlight {
            file_type: "rust".to_string(),
            file_match: vec![".rs".to_string()],
            keywords,
            singleline_comment_start: Some("//".to_string()),
            multiline_comment_start: Some("/*".to_string()),
            multiline_comment_end: Some("*/".to_string()),
            flags: HL_HIGHLIGHT_NUMBERS | HL_HIGHLIGHT_STRINGS,
        }
    }
    
    fn create_python_syntax() -> SyntaxHighlight {
        let keywords = vec![
            "and", "as", "assert", "break", "class", "continue", "def", "del", 
            "elif", "else", "except", "exec", "finally", "for", "from", "global", 
            "if", "import", "in", "is", "lambda", "not", "or", "pass", "print", 
            "raise", "return", "try", "while", "with", "yield", "async", "await",
            "nonlocal", "False", "True", "None",
            "int|", "float|", "str|", "bool|", "list|", "dict|", "tuple|", "set|",
            "object|", "type|", "len|", "range|", "enumerate|", "zip|"
        ].iter().map(|s| s.to_string()).collect();
        
        SyntaxHighlight {
            file_type: "python".to_string(),
            file_match: vec![".py".to_string(), ".pyw".to_string()],
            keywords,
            singleline_comment_start: Some("#".to_string()),
            multiline_comment_start: Some("\"\"\"".to_string()),
            multiline_comment_end: Some("\"\"\"".to_string()),
            flags: HL_HIGHLIGHT_NUMBERS | HL_HIGHLIGHT_STRINGS,
        }
    }
    
    fn get_syntax_database() -> Vec<SyntaxHighlight> {
        vec![
            Self::create_c_syntax(),
            Self::create_rust_syntax(),
            Self::create_python_syntax(),
        ]
    }
    
    fn is_separator(c: char) -> bool {
        c.is_whitespace() || ",.()+-/*=~%<>[];".contains(c)
    }
    
    fn syntax_to_color(hl: HighlightType) -> u8 {
        match hl {
            HighlightType::Comment | HighlightType::MlComment => 36, // Cyan
            HighlightType::Keyword1 => 33, // Yellow
            HighlightType::Keyword2 => 32, // Green
            HighlightType::String => 35, // Magenta
            HighlightType::Number => 31, // Red
            HighlightType::Match => 34, // Blue
            HighlightType::Normal => 37, // White
        }
    }
    
    fn select_syntax_highlight(&mut self) {
        self.syntax = None;
        if let Some(filename) = &self.filename {
            let db = Self::get_syntax_database();
            for syntax in db {
                for pattern in &syntax.file_match {
                    if filename.contains(pattern) {
                        if pattern.starts_with('.') || filename.ends_with(pattern) {
                            self.syntax = Some(syntax.clone());
                            // Re-highlight all rows
                            for i in 0..self.rows.len() {
                                self.update_syntax(i);
                            }
                            return;
                        }
                    }
                }
            }
        }
    }
    
    fn update_syntax(&mut self, row_idx: usize) {
        if row_idx >= self.rows.len() {
            return;
        }
        
        let row = &self.rows[row_idx];
        let mut hl = vec![HighlightType::Normal; row.render.len()];
        
        if let Some(syntax) = &self.syntax {
            let mut prev_sep = true;
            let mut in_string = None::<char>;
            let mut in_comment = row_idx > 0 && self.rows[row_idx - 1].hl_open_comment;
            
            let scs = syntax.singleline_comment_start.as_ref().map(|s| s.as_str());
            let mcs = syntax.multiline_comment_start.as_ref().map(|s| s.as_str());
            let mce = syntax.multiline_comment_end.as_ref().map(|s| s.as_str());
            
            let render_chars: Vec<char> = row.render.chars().collect();
            let mut i = 0;
            
            while i < render_chars.len() {
                let c = render_chars[i];
                let prev_hl = if i > 0 { hl[i - 1] } else { HighlightType::Normal };
                
                // Single-line comments
                if let Some(scs_str) = scs {
                    if !in_string.is_some() && !in_comment {
                        if render_chars[i..].iter().collect::<String>().starts_with(scs_str) {
                            for j in i..hl.len() {
                                hl[j] = HighlightType::Comment;
                            }
                            break;
                        }
                    }
                }
                
                // Multi-line comments
                if let (Some(mcs_str), Some(mce_str)) = (mcs, mce) {
                    if in_string.is_none() {
                        if in_comment {
                            hl[i] = HighlightType::MlComment;
                            if render_chars[i..].iter().collect::<String>().starts_with(mce_str) {
                                for j in i..std::cmp::min(i + mce_str.len(), hl.len()) {
                                    hl[j] = HighlightType::MlComment;
                                }
                                i += mce_str.len();
                                in_comment = false;
                                prev_sep = true;
                                continue;
                            } else {
                                i += 1;
                                continue;
                            }
                        } else if render_chars[i..].iter().collect::<String>().starts_with(mcs_str) {
                            for j in i..std::cmp::min(i + mcs_str.len(), hl.len()) {
                                hl[j] = HighlightType::MlComment;
                            }
                            i += mcs_str.len();
                            in_comment = true;
                            continue;
                        }
                    }
                }
                
                // Strings
                if syntax.flags & HL_HIGHLIGHT_STRINGS != 0 {
                    if let Some(string_char) = in_string {
                        hl[i] = HighlightType::String;
                        if c == '\\' && i + 1 < render_chars.len() {
                            hl[i + 1] = HighlightType::String;
                            i += 2;
                            continue;
                        }
                        if c == string_char {
                            in_string = None;
                        }
                        i += 1;
                        prev_sep = true;
                        continue;
                    } else if c == '"' || c == '\'' {
                        in_string = Some(c);
                        hl[i] = HighlightType::String;
                        i += 1;
                        continue;
                    }
                }
                
                // Numbers
                if syntax.flags & HL_HIGHLIGHT_NUMBERS != 0 {
                    if (c.is_ascii_digit() && (prev_sep || prev_hl == HighlightType::Number)) ||
                       (c == '.' && prev_hl == HighlightType::Number) {
                        hl[i] = HighlightType::Number;
                        i += 1;
                        prev_sep = false;
                        continue;
                    }
                }
                
                // Keywords
                if prev_sep {
                    let mut found_keyword = false;
                    for keyword in &syntax.keywords {
                        let is_type = keyword.ends_with('|');
                        let kw = if is_type { &keyword[..keyword.len()-1] } else { keyword };
                        
                        let remaining: String = render_chars[i..].iter().collect();
                        if remaining.starts_with(kw) && 
                           (i + kw.len() >= render_chars.len() || Self::is_separator(render_chars[i + kw.len()])) {
                            for j in i..std::cmp::min(i + kw.len(), hl.len()) {
                                hl[j] = if is_type { HighlightType::Keyword2 } else { HighlightType::Keyword1 };
                            }
                            i += kw.len();
                            found_keyword = true;
                            break;
                        }
                    }
                    if found_keyword {
                        prev_sep = false;
                        continue;
                    }
                }
                
                prev_sep = Self::is_separator(c);
                i += 1;
            }
            
            // Update row's highlight state
            let changed = self.rows[row_idx].hl_open_comment != in_comment;
            self.rows[row_idx].hl_open_comment = in_comment;
            
            // Propagate to next row if comment state changed
            if changed && row_idx + 1 < self.rows.len() {
                self.update_syntax(row_idx + 1);
            }
        }
        
        self.rows[row_idx].hl = hl;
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
