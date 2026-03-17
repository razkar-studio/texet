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

pub struct Renderer {
    pub scroll: Scroll,
    pub status: String,
    pub message: String,
    pub quit_confirm_armed: bool,
    pub syntax: SyntaxHighlighter,
    pub gutter_width: usize,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            scroll: Scroll::default(),
            status: String::new(),
            message: String::new(),
            quit_confirm_armed: false,
            syntax: SyntaxHighlighter::default(),
            gutter_width: 0,
        }
    }
}

impl Renderer {
    const TAB_STOP: usize = 4;
    const SCROLL_MARGIN: usize = 2;

    // UI Colors mimicking Micro
    const COLOR_LINE_HIGHLIGHT: Color = Color::Rgb {
        r: 40,
        g: 40,
        b: 40,
    };
    const COLOR_GUTTER_FOREGROUND: Color = Color::Rgb {
        r: 100,
        g: 100,
        b: 100,
    };
    const COLOR_GUTTER_ACTIVE_FG: Color = Color::Rgb {
        r: 0,
        g: 255,
        b: 255,
    }; // Cyan for active line
    const COLOR_SELECTION_BG: Color = Color::Rgb {
        r: 60,
        g: 70,
        b: 110,
    };
    const COLOR_DIVIDER: Color = Color::Rgb {
        r: 60,
        g: 60,
        b: 60,
    };

    pub fn render(&mut self, buf: &Buffer) -> Result<(), Error> {
        let size = Terminal::size()?;
        self.gutter_width = format!("{}", buf.line_count()).len() + 3;

        self.ensure_cursor_visible(buf, size);
        self.clamp_scroll(buf, size);

        Terminal::hide_caret()?;
        Terminal::move_caret_to(Position::default())?;

        let text_height = size.height.saturating_sub(2);
        let syntax = self.syntax.syntax_for_path(buf.file_path.as_deref());
        let show_welcome = is_empty_buffer(buf) && buf.file_path.is_none();
        let welcome_row = text_height / 3;

        for screen_row in 0..text_height {
            let file_row = self.scroll.y.saturating_add(screen_row);
            let is_active_line = file_row == buf.cursor().line && !show_welcome;

            // FIX: Always reset at start of line
            Terminal::reset_style()?;

            if is_active_line {
                Terminal::set_bg(Self::COLOR_LINE_HIGHLIGHT)?;
            }

            // Clear the line while the background color is set (mimics Micro's full-width highlight)
            Terminal::clear_line()?;

            if show_welcome && screen_row == welcome_row {
                Terminal::set_fg(Color::White)?;
                Terminal::print(welcome_message_line1(size.width))?;
            } else if show_welcome && screen_row == welcome_row.saturating_add(1) {
                Terminal::set_fg(Color::Rgb {
                    r: 150,
                    g: 150,
                    b: 200,
                })?;
                Terminal::print(welcome_message_line2(size.width))?;
            } else if file_row < buf.line_count() {
                // 1. Gutter
                if is_active_line {
                    Terminal::set_fg(Self::COLOR_GUTTER_ACTIVE_FG)?;
                } else {
                    Terminal::set_fg(Self::COLOR_GUTTER_FOREGROUND)?;
                }
                Terminal::print(format!(
                    "{:>width$} ",
                    file_row + 1,
                    width = self.gutter_width - 2
                ))?;

                Terminal::set_fg(Self::COLOR_DIVIDER)?;
                Terminal::print("│")?;

                // 2. Line Content
                let line = buf.line_string(file_row);
                self.draw_line(
                    buf,
                    syntax,
                    file_row,
                    &line,
                    size.width.saturating_sub(self.gutter_width),
                    is_active_line,
                )?;
            } else {
                Terminal::set_fg(Color::DarkGrey)?;
                Terminal::print("~")?;
            }

            // FIX: EXPLICITLY reset style BEFORE the newline to prevent "underline" bleeding
            Terminal::reset_style()?;
            Terminal::print("\r\n")?;
        }

        self.draw_status_bar(buf, size.width)?;
        Terminal::reset_style()?;
        Terminal::print("\r\n")?;
        self.draw_message_bar(size.width)?;

        let caret = self.calculate_caret_position(buf);
        Terminal::move_caret_to(caret)?;

        Terminal::show_caret()?;
        Terminal::execute()?;
        Ok(())
    }

    fn calculate_caret_position(&self, buf: &Buffer) -> Position {
        let v_col = self.get_visual_col(buf, buf.cursor().line, buf.cursor().col);
        Position {
            row: buf.cursor().line.saturating_sub(self.scroll.y),
            col: v_col
                .saturating_sub(self.scroll.x)
                .saturating_add(self.gutter_width),
        }
    }

    fn ensure_cursor_visible(&mut self, buf: &Buffer, viewport: Size) {
        let text_height = viewport.height.saturating_sub(2);
        let text_width = viewport.width.saturating_sub(self.gutter_width);
        let cursor = buf.cursor();
        let v_col = self.get_visual_col(buf, cursor.line, cursor.col);

        if cursor.line < self.scroll.y + Self::SCROLL_MARGIN {
            self.scroll.y = cursor.line.saturating_sub(Self::SCROLL_MARGIN);
        } else if cursor.line >= self.scroll.y + text_height.saturating_sub(Self::SCROLL_MARGIN) {
            self.scroll.y = cursor
                .line
                .saturating_add(Self::SCROLL_MARGIN + 1)
                .saturating_sub(text_height);
        }

        if v_col < self.scroll.x + Self::SCROLL_MARGIN {
            self.scroll.x = v_col.saturating_sub(Self::SCROLL_MARGIN);
        } else if v_col >= self.scroll.x + text_width.saturating_sub(Self::SCROLL_MARGIN) {
            self.scroll.x = v_col
                .saturating_add(Self::SCROLL_MARGIN + 1)
                .saturating_sub(text_width);
        }
    }

    fn get_visual_col(&self, buf: &Buffer, line_idx: usize, char_idx: usize) -> usize {
        let line = buf.line_string(line_idx);
        let mut visual_col = 0;
        for (i, ch) in line.chars().enumerate() {
            if i >= char_idx {
                break;
            }
            if ch == '\t' {
                visual_col += Self::TAB_STOP - (visual_col % Self::TAB_STOP);
            } else {
                visual_col += 1;
            }
        }
        visual_col
    }

    fn draw_line(
        &self,
        buf: &Buffer,
        syntax: Option<&syntect::parsing::SyntaxReference>,
        line_idx: usize,
        line: &str,
        width: usize,
        is_active_line: bool,
    ) -> Result<(), Error> {
        let sel = buf.selection();
        let mut expanded = String::new();
        let mut visual_to_char_idx = Vec::new();

        for (c_idx, ch) in line.chars().enumerate() {
            if ch == '\t' {
                let spaces = Self::TAB_STOP - (expanded.len() % Self::TAB_STOP);
                for _ in 0..spaces {
                    visual_to_char_idx.push(c_idx);
                    expanded.push(' ');
                }
            } else {
                visual_to_char_idx.push(c_idx);
                expanded.push(ch);
            }
        }

        let start = self.scroll.x.min(expanded.len());
        let end = (start + width).min(expanded.len());
        let visible_text = &expanded[start..end];
        let regions = self.syntax.highlight_line(syntax, visible_text);
        let mut current_vcol = start;

        for (style, text) in regions {
            let fg = Color::Rgb {
                r: style.foreground.r,
                g: style.foreground.g,
                b: style.foreground.b,
            };
            Terminal::set_fg(fg)?;

            for ch in text.chars() {
                let original_char_idx = visual_to_char_idx.get(current_vcol).copied().unwrap_or(0);

                if is_selected(sel, line_idx, original_char_idx) {
                    Terminal::set_bg(Self::COLOR_SELECTION_BG)?;
                } else if is_active_line {
                    Terminal::set_bg(Self::COLOR_LINE_HIGHLIGHT)?;
                } else {
                    Terminal::set_bg(Color::Reset)?;
                }

                Terminal::print(ch)?;
                current_vcol += 1;
            }
        }

        // Fill remaining highlight to end of screen
        if is_active_line {
            let drawn_width = current_vcol.saturating_sub(start);
            let remaining = width.saturating_sub(drawn_width);
            if remaining > 0 {
                Terminal::set_bg(Self::COLOR_LINE_HIGHLIGHT)?;
                Terminal::print(" ".repeat(remaining))?;
            }
        }

        Ok(())
    }

    fn draw_status_bar(&mut self, buf: &Buffer, width: usize) -> Result<(), Error> {
        let path = buf
            .file_path
            .as_deref()
            .and_then(|p| p.to_str())
            .unwrap_or("[No Name]");
        let dirty = if buf.dirty { "*" } else { "" };
        let status_text = format!(
            " {path}{dirty} | Ln {}, Col {} ",
            buf.cursor().line + 1,
            buf.cursor().col + 1
        );

        Terminal::reset_style()?;
        Terminal::clear_line()?;
        Terminal::set_bg(Color::Rgb {
            r: 0,
            g: 120,
            b: 215,
        })?;
        Terminal::set_fg(Color::White)?;
        Terminal::print(pad_to_width(&status_text, width))?;
        Terminal::reset_style()?;
        Ok(())
    }

    fn draw_message_bar(&self, width: usize) -> Result<(), Error> {
        Terminal::reset_style()?;
        Terminal::clear_line()?;
        Terminal::print(pad_to_width(&self.message, width))?;
        Ok(())
    }

    fn clamp_scroll(&mut self, buf: &Buffer, viewport: Size) {
        let text_height = viewport.height.saturating_sub(2).max(1);
        let max_y = buf.line_count().saturating_sub(1);
        if self.scroll.y > max_y {
            self.scroll.y = max_y;
        }
    }
}

fn pad_to_width(s: &str, width: usize) -> String {
    let mut out = s.to_owned();
    let char_count = out.chars().count();
    if char_count > width {
        out.chars().take(width).collect()
    } else {
        out.push_str(&" ".repeat(width.saturating_sub(char_count)));
        out
    }
}

fn is_empty_buffer(buf: &Buffer) -> bool {
    buf.line_count() <= 1 && buf.line_len_chars(0) == 0
}

fn welcome_message_line1(width: usize) -> String {
    centered_welcome_line(width, &format!(" {NAME} editor -- version {VERSION} "))
}

fn welcome_message_line2(width: usize) -> String {
    centered_welcome_line(width, " Type to begin | Ctrl+Q to quit ")
}

fn centered_welcome_line(width: usize, line: &str) -> String {
    let msg_len = line.chars().count();
    let padding = width.saturating_sub(msg_len) / 2;
    let mut out = format!("~{}{}", " ".repeat(padding), line);
    out.chars().take(width).collect()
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
