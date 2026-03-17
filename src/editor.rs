use crossterm::event::{
    Event::{self, Key},
    KeyEvent, KeyEventKind, read,
};
use std::io::Error;
use std::path::PathBuf;

mod buffer;
mod clipboard;
mod io;
mod keymap;
mod render;
mod selection;
mod syntax;
mod terminal;

use buffer::Buffer;
use clipboard::Clipboard;
use keymap::{Command, map_key_normal, map_key_prompt};
use render::Renderer;
use selection::Cursor;
use terminal::{Position, Terminal};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum Mode {
    Normal,
    Prompt(PromptKind),
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum PromptKind {
    Open,
    SaveAs,
}

pub struct Editor {
    should_quit: bool,
    buf: Buffer,
    renderer: Renderer,
    clipboard: Clipboard,
    mode: Mode,
    prompt: String,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            buf: Buffer::default(),
            renderer: Renderer::default(),
            clipboard: Clipboard::new(),
            mode: Mode::Normal,
            prompt: String::new(),
        }
    }

    pub fn run(&mut self, args: Vec<String>) {
        Terminal::initialize().unwrap();
        self.open_from_args(args);
        let result = self.repl();
        Terminal::terminate().unwrap();
        result.unwrap();
    }

    fn repl(&mut self) -> Result<(), Error> {
        loop {
            self.refresh_screen()?;
            if self.should_quit {
                break;
            }
            let event = read()?;
            self.evaluate_event(&event)?;
        }
        Ok(())
    }

    fn evaluate_event(&mut self, event: &Event) -> Result<(), Error> {
        if let Key(KeyEvent {
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            // crossterm exposes Event::Key(KeyEvent) but we already matched it.
            // Grab the inner KeyEvent from the pattern.
            let key_event = match event {
                Event::Key(k) => *k,
                _ => return Ok(()),
            };
            let cmd = match self.mode {
                Mode::Normal => map_key_normal(key_event),
                Mode::Prompt(_) => map_key_prompt(key_event),
            };
            self.apply_command(cmd)?;
        }
        Ok(())
    }

    fn refresh_screen(&mut self) -> Result<(), Error> {
        self.renderer.message = match self.mode {
            Mode::Prompt(PromptKind::Open) => format!("Open: {}", self.prompt),
            Mode::Prompt(PromptKind::SaveAs) => format!("Save as: {}", self.prompt),
            Mode::Normal => self.renderer.message.clone(),
        };
        self.renderer.render(&self.buf)?;
        if self.should_quit {
            return Ok(());
        }
        let caret = self.renderer.caret_position(self.buf.cursor());
        Terminal::move_caret_to(Position {
            col: caret.col,
            row: caret.row,
        })?;
        Ok(())
    }

    fn apply_command(&mut self, cmd: Command) -> Result<(), Error> {
        match self.mode {
            Mode::Prompt(kind) => self.apply_prompt_command(kind, cmd),
            Mode::Normal => self.apply_normal_command(cmd),
        }
        Ok(())
    }

    fn apply_prompt_command(&mut self, kind: PromptKind, cmd: Command) {
        match cmd {
            Command::PromptChar(ch) => self.prompt.push(ch),
            Command::PromptBackspace => {
                self.prompt.pop();
            }
            Command::PromptCancel => {
                self.mode = Mode::Normal;
                self.prompt.clear();
                self.renderer.message.clear();
            }
            Command::PromptAccept => {
                let input = self.prompt.trim().to_owned();
                self.mode = Mode::Normal;
                self.prompt.clear();
                if input.is_empty() {
                    self.renderer.message = "Cancelled".to_owned();
                    return;
                }
                match kind {
                    PromptKind::Open => self.open_path(PathBuf::from(input)),
                    PromptKind::SaveAs => self.save_as(PathBuf::from(input)),
                }
            }
            _ => {}
        }
    }

    fn apply_normal_command(&mut self, cmd: Command) {
        match cmd {
            Command::Quit => {
                if self.buf.dirty && !self.renderer.quit_confirm_armed {
                    self.renderer.message =
                        "Unsaved changes. Press Ctrl+Q again to quit.".to_owned();
                    self.renderer.quit_confirm_armed = true;
                } else {
                    self.should_quit = true;
                }
            }
            Command::Save => self.save(),
            Command::OpenPrompt => {
                self.mode = Mode::Prompt(PromptKind::Open);
                self.prompt.clear();
            }
            Command::NewBuffer => {
                self.buf = Buffer::default();
                self.renderer.message = "New buffer".to_owned();
                self.renderer.quit_confirm_armed = false;
            }
            Command::Copy => {
                if let Some(t) = self.buf.extract_selection_text() {
                    self.clipboard.set_text(t);
                    self.renderer.message = "Copied".to_owned();
                }
            }
            Command::Cut => {
                if let Some(t) = self.buf.extract_selection_text() {
                    self.clipboard.set_text(t);
                    self.buf.delete_selection_if_any();
                    self.renderer.message = "Cut".to_owned();
                }
            }
            Command::Paste => {
                let t = self.clipboard.get_text();
                self.buf.insert_str(&t);
            }
            Command::Undo => self.buf.undo(),
            Command::Redo => self.buf.redo(),
            Command::MoveLeft => self.buf.move_left(),
            Command::MoveRight => self.buf.move_right(),
            Command::MoveUp => self.buf.move_up(),
            Command::MoveDown => self.buf.move_down(),
            Command::Home => self.buf.move_home(),
            Command::End => self.buf.move_end(),
            Command::PageUp => {
                let h = Terminal::size()
                    .ok()
                    .map(|s| s.height.saturating_sub(2))
                    .unwrap_or(1);
                for _ in 0..h {
                    self.buf.move_up();
                }
            }
            Command::PageDown => {
                let h = Terminal::size()
                    .ok()
                    .map(|s| s.height.saturating_sub(2))
                    .unwrap_or(1);
                for _ in 0..h {
                    self.buf.move_down();
                }
            }
            Command::SelectLeft => self.buf.select_move(Buffer::move_left),
            Command::SelectRight => self.buf.select_move(Buffer::move_right),
            Command::SelectUp => self.buf.select_move(Buffer::move_up),
            Command::SelectDown => self.buf.select_move(Buffer::move_down),
            Command::InsertTab => self.handle_insert_str("\t"),
            Command::InsertNewline => self.handle_insert_char('\n'),
            Command::Backspace => self.buf.backspace(),
            Command::Delete => self.buf.delete(),
            Command::InsertChar(ch) => self.handle_insert_char(ch),
            Command::Noop
            | Command::PromptAccept
            | Command::PromptBackspace
            | Command::PromptCancel
            | Command::PromptChar(_) => {}
        }

        if !matches!(cmd, Command::Quit) {
            self.renderer.quit_confirm_armed = false;
        }
    }

    fn handle_insert_str(&mut self, s: &str) {
        self.buf.insert_str(s);
    }

    fn handle_insert_char(&mut self, ch: char) {
        if ch == '\n' {
            self.buf.newline();
            return;
        }

        if let Some(close) = autoclose_pair(ch) {
            if let Some(selected) = self.buf.extract_selection_text() {
                let open = ch.to_string();
                let close_s = close.to_string();
                let mut wrapped = String::new();
                wrapped.push_str(&open);
                wrapped.push_str(&selected);
                wrapped.push_str(&close_s);
                self.buf.delete_selection_if_any();
                self.buf.insert_str(&wrapped);
                // Put cursor after opening delimiter.
                let cur = self.buf.cursor();
                self.buf.set_cursor(Cursor {
                    line: cur.line,
                    col: cur.col.saturating_sub(close_s.chars().count()),
                });
                return;
            }

            self.buf.insert_char(ch);
            self.buf.insert_char(close);
            self.buf.move_left();
            return;
        }

        if is_closing_delim(ch) && self.try_skip_over_closing(ch) {
            return;
        }

        self.buf.insert_char(ch);
    }

    fn try_skip_over_closing(&mut self, ch: char) -> bool {
        let cur = self.buf.cursor();
        let line = self.buf.line_string(cur.line);
        if let Some(next) = line.chars().nth(cur.col) {
            if next == ch {
                self.buf.move_right();
                return true;
            }
        }
        false
    }

    fn open_from_args(&mut self, args: Vec<String>) {
        if let Some(path) = args.into_iter().next() {
            self.open_path(PathBuf::from(path));
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        match io::load_file(&path) {
            Ok(s) => {
                self.buf = Buffer::from_string(&s);
                self.buf.file_path = Some(path);
                self.renderer.message = "Opened".to_owned();
                self.renderer.quit_confirm_armed = false;
            }
            Err(e) => {
                self.renderer.message = format!("Open failed: {e}");
            }
        }
    }

    fn save(&mut self) {
        if let Some(path) = self.buf.file_path.clone() {
            self.save_to(path);
        } else {
            self.mode = Mode::Prompt(PromptKind::SaveAs);
            self.prompt.clear();
        }
    }

    fn save_as(&mut self, path: PathBuf) {
        self.save_to(path);
    }

    fn save_to(&mut self, path: PathBuf) {
        let contents = self.buf.rope().to_string();
        match io::save_file(&path, &contents) {
            Ok(()) => {
                self.buf.file_path = Some(path);
                self.buf.dirty = false;
                self.renderer.message = "Saved".to_owned();
            }
            Err(e) => self.renderer.message = format!("Save failed: {e}"),
        }
    }
}

fn autoclose_pair(open: char) -> Option<char> {
    match open {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        '\'' => Some('\''),
        _ => None,
    }
}

fn is_closing_delim(ch: char) -> bool {
    matches!(ch, ')' | ']' | '}' | '"' | '\'')
}
