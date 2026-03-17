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
    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }
    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn line_len_chars(&self, line: usize) -> usize {
        if line >= self.line_count() {
            return 0;
        }
        let slice = self.rope.line(line);
        let len = slice.len_chars();
        if len > 0 && slice.char(len - 1) == '\n' {
            len - 1
        } else {
            len
        }
    }

    pub fn line_string(&self, line: usize) -> String {
        if line >= self.line_count() {
            return String::new();
        }
        let mut s = self.rope.line(line).to_string();
        if s.ends_with('\n') {
            s.pop();
        }
        s
    }

    // --- Movement Logic ---

    pub fn move_left(&mut self) {
        self.clear_selection();
        if self.cursor.col > 0 {
            self.cursor.col -= 1;
        } else if self.cursor.line > 0 {
            self.cursor.line -= 1;
            self.cursor.col = self.line_len_chars(self.cursor.line);
        }
    }

    pub fn move_right(&mut self) {
        self.clear_selection();
        let len = self.line_len_chars(self.cursor.line);
        if self.cursor.col < len {
            self.cursor.col += 1;
        } else if self.cursor.line + 1 < self.line_count() {
            self.cursor.line += 1;
            self.cursor.col = 0;
        }
    }

    pub fn move_up(&mut self) {
        self.clear_selection();
        if self.cursor.line > 0 {
            self.cursor.line -= 1;
            self.cursor.col = self.cursor.col.min(self.line_len_chars(self.cursor.line));
        }
    }

    pub fn move_down(&mut self) {
        self.clear_selection();
        if self.cursor.line + 1 < self.line_count() {
            self.cursor.line += 1;
            self.cursor.col = self.cursor.col.min(self.line_len_chars(self.cursor.line));
        }
    }

    pub fn move_word_left(&mut self) {
        self.clear_selection();
        let mut idx = self.cursor_char_index();
        if idx == 0 {
            return;
        }
        let chars = self.rope.chars_at(idx);
        let mut iter = chars.reversed();

        // Skip initial whitespace
        while let Some(ch) = iter.next() {
            idx -= 1;
            if !ch.is_whitespace() {
                break;
            }
        }
        // Skip word characters
        while let Some(ch) = iter.next() {
            if ch.is_whitespace() {
                break;
            }
            idx -= 1;
        }
        self.cursor = self.cursor_from_char_index(idx);
    }

    pub fn move_word_right(&mut self) {
        self.clear_selection();
        let mut idx = self.cursor_char_index();
        let max = self.rope.len_chars();
        if idx >= max {
            return;
        }
        let mut iter = self.rope.chars_at(idx);

        // Skip initial non-whitespace
        while let Some(ch) = iter.next() {
            idx += 1;
            if ch.is_whitespace() {
                break;
            }
        }
        // Skip following whitespace
        while let Some(ch) = iter.next() {
            if !ch.is_whitespace() {
                break;
            }
            idx += 1;
        }
        self.cursor = self.cursor_from_char_index(idx);
    }

    pub fn move_home(&mut self) {
        self.clear_selection();
        self.cursor.col = 0;
    }

    pub fn move_end(&mut self) {
        self.clear_selection();
        self.cursor.col = self.line_len_chars(self.cursor.line);
    }

    // --- Selection Logic ---

    pub fn select_all(&mut self) {
        let last_line = self.line_count().saturating_sub(1);
        let last_col = self.line_len_chars(last_line);
        self.selection = Some(Selection {
            anchor: Cursor { line: 0, col: 0 },
            active: Cursor {
                line: last_line,
                col: last_col,
            },
        });
        self.cursor = Cursor {
            line: last_line,
            col: last_col,
        };
    }

    pub fn select_move<F: FnOnce(&mut Self)>(&mut self, f: F) {
        let anchor = self.selection.map(|s| s.anchor).unwrap_or(self.cursor);
        f(self); // Execute move (this will clear selection, but we restore/update it)
        self.selection = Some(Selection {
            anchor,
            active: self.cursor,
        });
    }

    // --- Editing Logic ---

    pub fn insert_str(&mut self, s: &str) {
        let before = self.cursor;
        let (start_char, replaced) = self.take_selection_if_any();
        self.rope.insert(start_char, s);
        self.dirty = true;
        self.cursor = self.cursor_after_inserting_from(self.cursor_from_char_index(start_char), s);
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
        self.insert_str(ch.encode_utf8(&mut buf));
    }

    pub fn newline(&mut self) {
        self.insert_char('\n');
    }

    pub fn backspace(&mut self) {
        if !self.delete_selection_if_any().is_empty() {
            return;
        }
        let before = self.cursor;
        if before.line == 0 && before.col == 0 {
            return;
        }
        self.move_left();
        let start = self.cursor_char_index();
        let deleted = self.rope.slice(start..start + 1).to_string();
        self.rope.remove(start..start + 1);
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
            return;
        }
        let before = self.cursor;
        let start = self.cursor_char_index();
        if start >= self.rope.len_chars() {
            return;
        }
        let deleted = self.rope.slice(start..start + 1).to_string();
        self.rope.remove(start..start + 1);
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

    pub fn undo(&mut self) {
        if let Some(step) = self.undo.pop() {
            let start = step.start_char;
            if !step.inserted.is_empty() {
                let end = start + step.inserted.chars().count();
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
    }

    pub fn redo(&mut self) {
        if let Some(step) = self.redo.pop() {
            let start = step.start_char;
            if !step.deleted.is_empty() {
                let end = start + step.deleted.chars().count();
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
    }

    pub fn extract_selection_text(&self) -> Option<String> {
        let (start, end) = self.selection_char_range(self.selection?)?;
        Some(self.rope.slice(start..end).to_string())
    }

    pub fn delete_selection_if_any(&mut self) -> String {
        let before = self.cursor;
        let (start, deleted) = self.take_selection_if_any();
        if !deleted.is_empty() {
            self.undo.push(UndoStep {
                start_char: start,
                deleted: deleted.clone(),
                inserted: String::new(),
                cursor_before: before,
                cursor_after: self.cursor,
            });
            self.redo.clear();
        }
        deleted
    }

    // --- Internal Helpers ---

    pub fn cursor_char_index(&self) -> usize {
        self.rope.line_to_char(self.cursor.line) + self.cursor.col
    }

    fn cursor_from_char_index(&self, char_idx: usize) -> Cursor {
        let line = self.rope.char_to_line(char_idx);
        let col = char_idx - self.rope.line_to_char(line);
        Cursor { line, col }
    }

    fn cursor_after_inserting_from(&self, from: Cursor, inserted: &str) -> Cursor {
        let mut cur = from;
        for ch in inserted.chars() {
            if ch == '\n' {
                cur.line += 1;
                cur.col = 0;
            } else {
                cur.col += 1;
            }
        }
        cur
    }

    fn take_selection_if_any(&mut self) -> (usize, String) {
        if let Some(sel) = self.selection {
            if !sel.is_empty() {
                if let Some((start, end)) = self.selection_char_range(sel) {
                    let deleted = self.rope.slice(start..end).to_string();
                    self.rope.remove(start..end);
                    self.cursor = self.cursor_from_char_index(start);
                    self.selection = None;
                    self.dirty = true;
                    return (start, deleted);
                }
            }
        }
        (self.cursor_char_index(), String::new())
    }

    fn selection_char_range(&self, sel: Selection) -> Option<(usize, usize)> {
        let (s, e) = sel.normalized();
        let start_idx = self.rope.try_line_to_char(s.line).ok()? + s.col;
        let end_idx = self.rope.try_line_to_char(e.line).ok()? + e.col;
        Some((start_idx, end_idx))
    }
}
