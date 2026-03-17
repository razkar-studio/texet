use crate::editor::selection::{Cursor, Selection};
use ropey::Rope;

#[derive(Clone, Debug)]
pub struct UndoStep {
    pub start_char: usize,
    pub deleted: String,
    pub inserted: String,
    pub cursor_before: Cursor,
    pub cursor_after: Cursor,
}

#[derive(Debug)]
pub struct Buffer {
    rope: Rope,
    cursor: Cursor,
    selection: Option<Selection>,
    pub dirty: bool,
    pub file_path: Option<std::path::PathBuf>,
    undo: Vec<UndoStep>,
    redo: Vec<UndoStep>,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            rope: Rope::new(),
            cursor: Cursor::default(),
            selection: None,
            dirty: false,
            file_path: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl Buffer {
    pub fn from_string(s: &str) -> Self {
        Self {
            rope: Rope::from_str(s),
            cursor: Cursor::default(),
            selection: None,
            dirty: false,
            file_path: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.cursor = self.clamp_cursor(cursor);
    }

    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn set_selection(&mut self, sel: Selection) {
        self.selection = Some(Selection::new(
            self.clamp_cursor(sel.anchor),
            self.clamp_cursor(sel.active),
        ));
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn line_len_chars(&self, line: usize) -> usize {
        let slice = self.rope.line(line);
        let len = slice.len_chars();
        if len == 0 {
            return 0;
        }
        if slice.char(len.saturating_sub(1)) == '\n' {
            len.saturating_sub(1)
        } else {
            len
        }
    }

    pub fn line_string(&self, line: usize) -> String {
        let mut s = self.rope.line(line).to_string();
        if s.ends_with('\n') {
            s.pop();
        }
        s
    }

    pub fn move_left(&mut self) {
        self.clear_selection();
        let c = self.cursor;
        if c.col > 0 {
            self.cursor.col = self.cursor.col.saturating_sub(1);
        } else if c.line > 0 {
            self.cursor.line = self.cursor.line.saturating_sub(1);
            self.cursor.col = self.line_len_chars(self.cursor.line);
        }
    }

    pub fn move_right(&mut self) {
        self.clear_selection();
        let c = self.cursor;
        let line_len = self.line_len_chars(c.line);
        if c.col < line_len {
            self.cursor.col = self.cursor.col.saturating_add(1);
        } else if c.line.saturating_add(1) < self.line_count() {
            self.cursor.line = self.cursor.line.saturating_add(1);
            self.cursor.col = 0;
        }
    }

    pub fn move_up(&mut self) {
        self.clear_selection();
        if self.cursor.line > 0 {
            self.cursor.line = self.cursor.line.saturating_sub(1);
            self.cursor.col = self.cursor.col.min(self.line_len_chars(self.cursor.line));
        }
    }

    pub fn move_down(&mut self) {
        self.clear_selection();
        if self.cursor.line.saturating_add(1) < self.line_count() {
            self.cursor.line = self.cursor.line.saturating_add(1);
            self.cursor.col = self.cursor.col.min(self.line_len_chars(self.cursor.line));
        }
    }

    pub fn move_home(&mut self) {
        self.clear_selection();
        self.cursor.col = 0;
    }

    pub fn move_end(&mut self) {
        self.clear_selection();
        self.cursor.col = self.line_len_chars(self.cursor.line);
    }

    pub fn select_move<F: FnOnce(&mut Self)>(&mut self, f: F) {
        let anchor = self.selection.map_or(self.cursor, |s| s.anchor);
        f(self);
        let active = self.cursor;
        self.selection = Some(Selection::new(anchor, active));
    }

    pub fn insert_str(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let before = self.cursor;
        let (start_char, replaced) = self.take_selection_if_any();
        let insertion_cursor = self.cursor;
        self.rope.insert(start_char, s);
        self.dirty = true;
        self.cursor = self.cursor_after_inserting_from(insertion_cursor, s);
        self.undo.push(UndoStep {
            start_char,
            deleted: replaced,
            inserted: s.to_owned(),
            cursor_before: before,
            cursor_after: self.cursor,
        });
        self.redo.clear();
    }

    pub fn insert_char(&mut self, ch: char) {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        self.insert_str(s);
    }

    pub fn backspace(&mut self) {
        if !self.delete_selection_if_any().is_empty() {
            self.dirty = true;
            return;
        }
        let before = self.cursor;
        if before.line == 0 && before.col == 0 {
            return;
        }
        self.move_left();
        let start = self.cursor_char_index();
        let deleted = self.rope.slice(start..=start).to_string();
        self.rope.remove(start..=start);
        self.dirty = true;
        self.undo.push(UndoStep {
            start_char: start,
            deleted,
            inserted: String::new(),
            cursor_before: before,
            cursor_after: self.cursor,
        });
        self.redo.clear();
    }

    pub fn delete(&mut self) {
        if !self.delete_selection_if_any().is_empty() {
            self.dirty = true;
            return;
        }
        let before = self.cursor;
        let start = self.cursor_char_index();
        if start >= self.rope.len_chars() {
            return;
        }
        let deleted = self.rope.slice(start..=start).to_string();
        self.rope.remove(start..=start);
        self.dirty = true;
        self.undo.push(UndoStep {
            start_char: start,
            deleted,
            inserted: String::new(),
            cursor_before: before,
            cursor_after: self.cursor,
        });
        self.redo.clear();
    }

    pub fn newline(&mut self) {
        self.insert_char('\n');
    }

    pub fn extract_selection_text(&self) -> Option<String> {
        let sel = self.selection?;
        let (start, end) = self.selection_char_range(sel);
        Some(self.rope.slice(start..end).to_string())
    }

    pub fn delete_selection_if_any(&mut self) -> String {
        let before = self.cursor;
        let (start, deleted) = self.take_selection_if_any();
        if deleted.is_empty() {
            return deleted;
        }
        self.undo.push(UndoStep {
            start_char: start,
            deleted: deleted.clone(),
            inserted: String::new(),
            cursor_before: before,
            cursor_after: self.cursor,
        });
        self.redo.clear();
        deleted
    }

    pub fn undo(&mut self) {
        let step = match self.undo.pop() {
            Some(s) => s,
            None => return,
        };
        let start = step.start_char;
        if !step.inserted.is_empty() {
            let end = start.saturating_add(step.inserted.chars().count());
            self.rope.remove(start..end);
        }
        if !step.deleted.is_empty() {
            self.rope.insert(start, &step.deleted);
        }
        self.cursor = step.cursor_before;
        self.selection = None;
        self.dirty = true;
        self.redo.push(step);
    }

    pub fn redo(&mut self) {
        let step = match self.redo.pop() {
            Some(s) => s,
            None => return,
        };
        let start = step.start_char;
        if !step.deleted.is_empty() {
            let end = start.saturating_add(step.deleted.chars().count());
            self.rope.remove(start..end);
        }
        if !step.inserted.is_empty() {
            self.rope.insert(start, &step.inserted);
        }
        self.cursor = step.cursor_after;
        self.selection = None;
        self.dirty = true;
        self.undo.push(step);
    }

    pub fn clamp_cursor(&self, cursor: Cursor) -> Cursor {
        let line = cursor.line.min(self.line_count().saturating_sub(1));
        let col = cursor.col.min(self.line_len_chars(line));
        Cursor { line, col }
    }

    pub fn cursor_char_index(&self) -> usize {
        let line_start = self.rope.line_to_char(self.cursor.line);
        line_start.saturating_add(self.cursor.col.min(self.line_len_chars(self.cursor.line)))
    }

    fn cursor_from_char_index(&self, char_idx: usize) -> Cursor {
        let line = self.rope.char_to_line(char_idx);
        let line_start = self.rope.line_to_char(line);
        Cursor {
            line,
            col: char_idx.saturating_sub(line_start),
        }
    }

    fn cursor_after_inserting_from(&self, from: Cursor, inserted: &str) -> Cursor {
        let mut cur = from;
        for ch in inserted.chars() {
            if ch == '\n' {
                cur.line = cur.line.saturating_add(1);
                cur.col = 0;
            } else {
                cur.col = cur.col.saturating_add(1);
            }
        }
        self.clamp_cursor(cur)
    }

    fn take_selection_if_any(&mut self) -> (usize, String) {
        let sel = match self.selection {
            Some(s) if !s.is_empty() => s,
            _ => return (self.cursor_char_index(), String::new()),
        };
        let (start, end) = self.selection_char_range(sel);
        let deleted = self.rope.slice(start..end).to_string();
        self.rope.remove(start..end);
        self.cursor = self.cursor_from_char_index(start);
        self.selection = None;
        self.dirty = true;
        (start, deleted)
    }

    fn selection_char_range(&self, sel: Selection) -> (usize, usize) {
        let (start, end) = sel.normalized();
        let start_idx = self
            .rope
            .line_to_char(start.line)
            .saturating_add(start.col.min(self.line_len_chars(start.line)));
        let end_idx = self
            .rope
            .line_to_char(end.line)
            .saturating_add(end.col.min(self.line_len_chars(end.line)));
        (start_idx, end_idx)
    }
}

