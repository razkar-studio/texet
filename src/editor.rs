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
use terminal::Terminal;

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
            self.evaluate_event(&event);
        }
        Ok(())
    }

    fn evaluate_event(&mut self, event: &Event) {
        if let Key(KeyEvent {
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            let key_event = match event {
                Event::Key(k) => *k,
                _ => return,
            };
            let cmd = match self.mode {
                Mode::Normal => map_key_normal(key_event),
                Mode::Prompt(_) => map_key_prompt(key_event),
            };
            self.apply_command(cmd);
        }
    }

    fn refresh_screen(&mut self) -> Result<(), Error> {
        self.renderer.message = match self.mode {
            Mode::Prompt(PromptKind::Open) => format!("Open: {}", self.prompt),
            Mode::Prompt(PromptKind::SaveAs) => format!("Save as: {}", self.prompt),
            Mode::Normal => self.renderer.message.clone(),
        };

        // Renderer handles the screen drawing, caret positioning, and flushing.
        self.renderer.render(&self.buf)?;
        Ok(())
    }

    fn apply_command(&mut self, cmd: Command) {
        match self.mode {
            Mode::Prompt(kind) => self.apply_prompt_command(kind, cmd),
            Mode::Normal => self.apply_normal_command(cmd),
        }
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
            Command::SelectAll => self.buf.select_all(),

            // Basic Movement
            Command::MoveLeft => self.buf.move_left(),
            Command::MoveRight => self.buf.move_right(),
            Command::MoveUp => self.buf.move_up(),
            Command::MoveDown => self.buf.move_down(),
            Command::MoveWordLeft => self.buf.move_word_left(),
            Command::MoveWordRight => self.buf.move_word_right(),
            Command::Home => self.buf.move_home(),
            Command::End => self.buf.move_end(),
            Command::PageUp => {
                let h = terminal::Terminal::size()
                    .ok()
                    .map_or(1, |s| s.height.saturating_sub(2));
                for _ in 0..h {
                    self.buf.move_up();
                }
            }
            Command::PageDown => {
                let h = terminal::Terminal::size()
                    .ok()
                    .map_or(1, |s| s.height.saturating_sub(2));
                for _ in 0..h {
                    self.buf.move_down();
                }
            }

            // Selection Movement
            Command::SelectLeft => self.buf.select_move(Buffer::move_left),
            Command::SelectRight => self.buf.select_move(Buffer::move_right),
            Command::SelectUp => self.buf.select_move(Buffer::move_up),
            Command::SelectDown => self.buf.select_move(Buffer::move_down),
            Command::SelectWordLeft => self.buf.select_move(Buffer::move_word_left),
            Command::SelectWordRight => self.buf.select_move(Buffer::move_word_right),
            Command::SelectHome => self.buf.select_move(Buffer::move_home),
            Command::SelectEnd => self.buf.select_move(Buffer::move_end),

            // Editing
            Command::InsertTab => self.buf.insert_str("\t"),
            Command::InsertNewline => self.buf.newline(),
            Command::Backspace => self.buf.backspace(),
            Command::Delete => self.buf.delete(),
            Command::InsertChar(ch) => self.buf.insert_char(ch),
            _ => {}
        }

        if !matches!(cmd, Command::Quit) {
            self.renderer.quit_confirm_armed = false;
        }
    }
    fn open_from_args(&mut self, args: Vec<String>) {
        if let Some(path) = args.into_iter().next() {
            self.open_path(PathBuf::from(path));
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        match io::load_file(&path) {
            Ok(s) => {
                self.buf = buffer::Buffer::from_string(&s);
                self.buf.file_path = Some(path);
                self.renderer.message = "Opened".to_owned();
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
