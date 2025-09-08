# Sejal Terminal

A vim-inspired terminal text editor built in Rust, featuring modal editing, syntax highlighting, and line numbers.

## Features

### 🎯 Modal Editing

- **Normal Mode**: Navigate and issue commands (default mode)
- **Insert Mode**: Edit text like a regular editor
- **Command Mode**: Execute vim-style commands

### ⌨️ Vim-Style Navigation

- **hjkl keys**: Navigate left, down, up, right in Normal mode
- **Arrow keys**: Work in all modes for convenience
- **Page Up/Down**: Navigate by screen
- **Home/End**: Jump to line beginning/end

### 💾 Vim-Style Commands

- `:w` - Save file
- `:q` - Quit (warns if unsaved changes exist)
- `:q!` - Force quit without saving
- `:wq` - Save and quit
- Press `:` in Normal mode to enter commands

### 🎨 Syntax Highlighting

Supports syntax highlighting for:

- **Rust** (`.rs` files)
- **Python** (`.py`, `.pyw` files)
- **C/C++** (`.c`, `.h`, `.cpp` files)

Features:

- Keywords highlighted in yellow
- Types highlighted in green
- Comments highlighted in cyan
- Strings highlighted in magenta
- Numbers highlighted in red

### 📊 Line Numbers

- Dynamic line numbers displayed on the left
- Current line number highlighted in bright yellow
- Auto-adjusting width based on file size

### 📱 Status Information

- **Status Bar**: Shows filename, line count, modification status, and current mode
- **Message Bar**: Displays commands being typed and status messages
- **File Type Detection**: Automatic detection based on file extension

### 🔍 Search Functionality

- **Ctrl+F**: Search through file with real-time highlighting
- **Arrow keys**: Navigate through search results
- **Escape**: Cancel search

## Installation

### Prerequisites

- Rust (latest stable version)
- Cargo

### Build from Source

```bash
git clone https://github.com/ishworii/sejal-terminal
cd sejal-terminal
cargo build --release
```

### Run

```bash
cargo run [filename]
```

## Usage

### Getting Started

1. Launch the editor: `cargo run filename.txt`
2. The editor starts in **Normal mode**
3. Press `i` to enter **Insert mode** and start typing
4. Press `Escape` to return to **Normal mode**
5. Use `:w` to save, `:q` to quit, or `:wq` to save and quit

### Key Bindings

#### Normal Mode

| Key          | Action                 |
|--------------|------------------------|
| `i`          | Enter Insert mode      |
| `:`          | Enter Command mode     |
| `h`          | Move left              |
| `j`          | Move down              |
| `k`          | Move up                |
| `l`          | Move right             |
| `Ctrl+F`     | Search                 |
| Arrow keys   | Navigate               |
| Page Up/Down | Navigate by screen     |
| Home/End     | Jump to line start/end |

#### Insert Mode

| Key            | Action                |
|----------------|-----------------------|
| `Escape`       | Return to Normal mode |
| `Enter`        | Insert new line       |
| `Tab`          | Insert 4 spaces       |
| `Backspace`    | Delete character      |
| `Delete`       | Delete next character |
| Arrow keys     | Navigate              |
| Regular typing | Insert text           |

#### Command Mode

| Command  | Action                    |
|----------|---------------------------|
| `:w`     | Save file                 |
| `:q`     | Quit (warns if unsaved)   |
| `:q!`    | Force quit without saving |
| `:wq`    | Save and quit             |
| `Escape` | Cancel command            |
| `Enter`  | Execute command           |

### File Support

The editor automatically detects file types and applies appropriate syntax highlighting:

- `.rs` → Rust syntax highlighting
- `.py`, `.pyw` → Python syntax highlighting
- `.c`, `.h`, `.cpp` → C/C++ syntax highlighting

## Architecture

### Core Components

- **Terminal**: Low-level terminal interface using crossterm
- **Editor**: Main editor logic with vim-style modal editing
- **Syntax Highlighting**: Token-based syntax highlighting system
- **Buffer Management**: Efficient text buffer with undo support

### Dependencies

- `crossterm`: Cross-platform terminal manipulation
- `std`: Standard Rust library for file I/O and collections

## Contributing

This editor was built as a learning project to understand:

- Terminal-based text editing
- Modal editing concepts from vim
- Rust programming patterns
- Syntax highlighting algorithms

Feel free to explore the code and suggest improvements!

## Acknowledgments

Inspired by:

- **vim**: The modal editing paradigm
- **kilo editor**: The foundation terminal editor tutorial
- **Rust community**: For excellent documentation and tools

## License

This project is open source and available under the MIT License.