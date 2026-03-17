use crate::editor::buffer::Buffer;
use crate::editor::selection::{Cursor, Selection};
use crate::editor::syntax::SyntaxHighlighter;
use crate::editor::terminal::{Position, Size, Terminal};
use crossterm::style::{Attribute, Color};
use std::io::Error;

const NAME: &str = env!("CARGO_PKG_NAME");
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Copy, Clone, Default)]
pub struct Scroll {
    pub x: usize,
    pub y: usize,
}

#[derive(Default)]
pub struct Renderer {
    pub scroll: Scroll,
    pub status: String,
    pub message: String,
    pub quit_confirm_armed: bool,
    pub syntax: SyntaxHighlighter,
}

impl Renderer {
    pub fn ensure_cursor_visible(&mut self, cursor: Cursor, viewport: Size) {
        let text_height = viewport.height.saturating_sub(2);
        if cursor.line < self.scroll.y {
            self.scroll.y = cursor.line;
        } else if cursor.line >= self.scroll.y.saturating_add(text_height) {
            self.scroll.y = cursor.line.saturating_sub(text_height.saturating_sub(1));
        }

        if cursor.col < self.scroll.x {
            self.scroll.x = cursor.col;
        } else if cursor.col >= self.scroll.x.saturating_add(viewport.width.saturating_sub(1)) {
            self.scroll.x = cursor.col.saturating_sub(viewport.width.saturating_sub(1));
        }
    }

    pub fn render(&mut self, buf: &Buffer) -> Result<(), Error> {
        let size = Terminal::size()?;
        self.ensure_cursor_visible(buf.cursor(), size);
        self.clamp_scroll(buf, size);

        Terminal::hide_caret()?;
        Terminal::move_caret_to(Position::default())?;

        let text_height = size.height.saturating_sub(2);
        let syntax = self.syntax.syntax_for_path(buf.file_path.as_deref());

        let show_welcome = is_empty_buffer(buf);
        if show_welcome {
            self.scroll = Scroll::default();
        }
        let welcome_row = text_height / 3;

        for screen_row in 0..text_height {
            Terminal::reset_style()?;
            Terminal::clear_line()?;
            let file_row = self.scroll.y.saturating_add(screen_row);
            if show_welcome && file_row == 0 && screen_row == welcome_row {
                Terminal::set_fg(Color::White)?;
                Terminal::print(welcome_message_line1(size.width))?;
            } else if show_welcome && file_row == 0 && screen_row == welcome_row.saturating_add(1) {
                Terminal::set_fg(Color::White)?;
                Terminal::print(welcome_message_line2(size.width))?;
            } else if file_row < buf.line_count() {
                let line = buf.line_string(file_row);
                self.draw_line(buf, syntax, file_row, &line, size.width)?;
            } else {
                Terminal::set_fg(Color::DarkGrey)?;
                Terminal::print("~")?;
            }
            Terminal::print("\r\n")?;
        }

        self.draw_status_bar(buf, size.width)?;
        Terminal::print("\r\n")?;
        self.draw_message_bar(size.width)?;

        Terminal::show_caret()?;
        Terminal::execute()?;
        Ok(())
    }

    pub fn caret_position(&self, cursor: Cursor) -> Position {
        Position {
            row: cursor.line.saturating_sub(self.scroll.y),
            col: cursor.col.saturating_sub(self.scroll.x),
        }
    }

    fn draw_line(
        &self,
        buf: &Buffer,
        syntax: Option<&syntect::parsing::SyntaxReference>,
        line_idx: usize,
        line: &str,
        width: usize,
    ) -> Result<(), Error> {
        let sel = buf.selection();
        let visible = clip_str(line, self.scroll.x, width);

        let regions = self.syntax.highlight_line(syntax, &visible);
        if sel.is_none() {
            for (style, text) in regions {
                let fg = Color::Rgb {
                    r: style.foreground.r,
                    g: style.foreground.g,
                    b: style.foreground.b,
                };
                Terminal::set_fg(fg)?;
                Terminal::print(text)?;
            }
            Terminal::reset_style()?;
            return Ok(());
        }

        // Selection rendering: we only consider per-line char columns (simple char-based).
        let mut col = self.scroll.x;
        for (style, text) in regions {
            let fg = Color::Rgb {
                r: style.foreground.r,
                g: style.foreground.g,
                b: style.foreground.b,
            };
            for ch in text.chars() {
                let in_sel = is_selected(sel, line_idx, col);
                if in_sel {
                    Terminal::set_attr(Attribute::Reverse)?;
                } else {
                    Terminal::set_attr(Attribute::NoReverse)?;
                }
                Terminal::set_fg(fg)?;
                Terminal::print(ch)?;
                col = col.saturating_add(1);
            }
        }
        Terminal::reset_style()?;
        Ok(())
    }

    fn draw_status_bar(&mut self, buf: &Buffer, width: usize) -> Result<(), Error> {
        let path = buf
            .file_path
            .as_deref()
            .and_then(|p| p.to_str())
            .unwrap_or("[No Name]");
        let dirty = if buf.dirty { "*" } else { "" };
        self.status = format!(
            "{path}{dirty}  Ln {}, Col {}",
            buf.cursor().line.saturating_add(1),
            buf.cursor().col.saturating_add(1)
        );
        Terminal::clear_line()?;
        Terminal::set_bg(Color::DarkGrey)?;
        Terminal::set_fg(Color::Black)?;
        Terminal::print(pad_to_width(&self.status, width))?;
        Terminal::reset_style()?;
        Ok(())
    }

    fn draw_message_bar(&self, width: usize) -> Result<(), Error> {
        Terminal::clear_line()?;
        Terminal::reset_style()?;
        Terminal::print(pad_to_width(&self.message, width))?;
        Ok(())
    }

    fn clamp_scroll(&mut self, buf: &Buffer, viewport: Size) {
        let text_height = viewport.height.saturating_sub(2).max(1);
        let max_y = buf
            .line_count()
            .saturating_sub(1)
            .saturating_sub(text_height.saturating_sub(1));
        self.scroll.y = self.scroll.y.min(max_y);
        // We keep x unbounded-ish (depends on longest line), but avoid growing when width is 0.
        if viewport.width == 0 {
            self.scroll.x = 0;
        }
    }
}

fn pad_to_width(s: &str, width: usize) -> String {
    let mut out = s.to_owned();
    if out.len() > width {
        out.truncate(width);
    } else {
        out.push_str(&" ".repeat(width.saturating_sub(out.len())));
    }
    out
}

fn clip_str(s: &str, start_col: usize, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    s.chars()
        .skip(start_col)
        .take(width)
        .collect::<String>()
}

fn is_empty_buffer(buf: &Buffer) -> bool {
    buf.line_count() == 1 && buf.line_len_chars(0) == 0
}

fn welcome_message_line1(width: usize) -> String {
    centered_welcome_line(width, &format!(" {NAME} editor -- version {VERSION} "))
}

fn welcome_message_line2(width: usize) -> String {
    centered_welcome_line(width, " a minimal cli texet editor ")
}

fn centered_welcome_line(width: usize, line: &str) -> String {
    let mut msg = line.to_owned();
    let len = msg.len();
    #[allow(clippy::integer_division)]
    let padding = (width.saturating_sub(len)) / 2;
    let spaces = " ".repeat(padding);
    msg = format!("~{spaces}{msg}");
    msg.truncate(width);
    msg
}

fn is_selected(sel: Option<Selection>, line: usize, col: usize) -> bool {
    let sel = match sel {
        Some(s) if !s.is_empty() => s,
        _ => return false,
    };
    let (start, end) = sel.normalized();
    if line < start.line || line > end.line {
        return false;
    }
    if start.line == end.line {
        return line == start.line && col >= start.col && col < end.col;
    }
    if line == start.line {
        return col >= start.col;
    }
    if line == end.line {
        return col < end.col;
    }
    true
}

