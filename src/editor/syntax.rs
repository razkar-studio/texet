use syntect::easy::HighlightLines;
use syntect::highlighting::{Style, Theme, ThemeSet};
use syntect::parsing::{SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

pub struct SyntaxHighlighter {
    ps: SyntaxSet,
    theme: Theme,
}

impl Default for SyntaxHighlighter {
    fn default() -> Self {
        let ps = SyntaxSet::load_defaults_newlines();
        let ts = ThemeSet::load_defaults();
        let theme = ts
            .themes
            .get("base16-ocean.dark")
            .or_else(|| ts.themes.values().next())
            .cloned()
            .unwrap_or_default();
        Self { ps, theme }
    }
}

impl SyntaxHighlighter {
    pub fn syntax_for_path(&self, path: Option<&std::path::Path>) -> Option<&SyntaxReference> {
        let path = path?;
        let ext = path.extension()?.to_str()?;
        self.ps.find_syntax_by_extension(ext)
    }

    pub fn highlight_line(&self, syntax: Option<&SyntaxReference>, line: &str) -> Vec<(Style, String)> {
        let syntax = syntax.unwrap_or_else(|| self.ps.find_syntax_plain_text());
        let mut h = HighlightLines::new(syntax, &self.theme);

        // syntect wants newline endings for best results; we feed it a single line with '\n'.
        let mut tmp = String::with_capacity(line.len().saturating_add(1));
        tmp.push_str(line);
        tmp.push('\n');
        let mut out = Vec::new();
        for l in LinesWithEndings::from(&tmp) {
            if let Ok(regions) = h.highlight_line(l, &self.ps) {
                for (style, text) in regions {
                    out.push((style, text.to_string()));
                }
            } else {
                out.push((Style::default(), line.to_owned()));
            }
        }
        // strip the extra newline text if present
        if let Some((_, last)) = out.last_mut()
            && last.ends_with('\n')
        {
            last.pop();
        }
        out
    }
}

