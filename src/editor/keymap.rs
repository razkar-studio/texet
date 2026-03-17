use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Copy, Clone, Debug)]
pub enum Command {
    Quit,
    Save,
    OpenPrompt,
    NewBuffer,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    Home,
    End,
    SelectLeft,
    SelectRight,
    SelectUp,
    SelectDown,
    InsertChar(char),
    InsertTab,
    InsertNewline,
    Backspace,
    Delete,
    PromptChar(char),
    PromptBackspace,
    PromptAccept,
    PromptCancel,
    Noop,
}

pub fn map_key_normal(ev: KeyEvent) -> Command {
    let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
    let shift = ev.modifiers.contains(KeyModifiers::SHIFT);
    match ev.code {
        KeyCode::Char('q') if ctrl => Command::Quit,
        KeyCode::Char('s') if ctrl => Command::Save,
        KeyCode::Char('o') if ctrl => Command::OpenPrompt,
        KeyCode::Char('n') if ctrl => Command::NewBuffer,
        KeyCode::Char('c') if ctrl => Command::Copy,
        KeyCode::Char('x') if ctrl => Command::Cut,
        KeyCode::Char('v') if ctrl => Command::Paste,
        KeyCode::Char('z') if ctrl => Command::Undo,
        KeyCode::Char('y') if ctrl => Command::Redo,
        KeyCode::Left if shift => Command::SelectLeft,
        KeyCode::Right if shift => Command::SelectRight,
        KeyCode::Up if shift => Command::SelectUp,
        KeyCode::Down if shift => Command::SelectDown,
        KeyCode::Left => Command::MoveLeft,
        KeyCode::Right => Command::MoveRight,
        KeyCode::Up => Command::MoveUp,
        KeyCode::Down => Command::MoveDown,
        KeyCode::PageUp => Command::PageUp,
        KeyCode::PageDown => Command::PageDown,
        KeyCode::Home => Command::Home,
        KeyCode::End => Command::End,
        KeyCode::Enter => Command::InsertNewline,
        KeyCode::Tab => Command::InsertTab,
        KeyCode::Backspace => Command::Backspace,
        KeyCode::Delete => Command::Delete,
        KeyCode::Char(ch) if !ctrl => Command::InsertChar(ch),
        _ => Command::Noop,
    }
}

pub fn map_key_prompt(ev: KeyEvent) -> Command {
    let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
    match ev.code {
        KeyCode::Esc => Command::PromptCancel,
        KeyCode::Enter => Command::PromptAccept,
        KeyCode::Backspace => Command::PromptBackspace,
        KeyCode::Char(ch) if !ctrl => Command::PromptChar(ch),
        _ => Command::Noop,
    }
}

