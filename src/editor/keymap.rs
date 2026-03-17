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
    SelectAll,
    // Movement
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    MoveWordLeft,
    MoveWordRight,
    Home,
    End,
    PageUp,
    PageDown,
    // Selection
    SelectLeft,
    SelectRight,
    SelectUp,
    SelectDown,
    SelectWordLeft,
    SelectWordRight,
    SelectHome,
    SelectEnd,
    // Editing
    InsertChar(char),
    InsertTab,
    InsertNewline,
    Backspace,
    Delete,
    // Prompt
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
        // Global Shortcuts
        KeyCode::Char('q') if ctrl => Command::Quit,
        KeyCode::Char('s') if ctrl => Command::Save,
        KeyCode::Char('o') if ctrl => Command::OpenPrompt,
        KeyCode::Char('n') if ctrl => Command::NewBuffer,
        KeyCode::Char('c') if ctrl => Command::Copy,
        KeyCode::Char('x') if ctrl => Command::Cut,
        KeyCode::Char('v') if ctrl => Command::Paste,
        KeyCode::Char('z') if ctrl => Command::Undo,
        KeyCode::Char('y') if ctrl => Command::Redo,
        KeyCode::Char('a') if ctrl => Command::SelectAll,

        // Selection (Shift + ...)
        KeyCode::Left if shift && ctrl => Command::SelectWordLeft,
        KeyCode::Right if shift && ctrl => Command::SelectWordRight,
        KeyCode::Left if shift => Command::SelectLeft,
        KeyCode::Right if shift => Command::SelectRight,
        KeyCode::Up if shift => Command::SelectUp,
        KeyCode::Down if shift => Command::SelectDown,
        KeyCode::Home if shift => Command::SelectHome,
        KeyCode::End if shift => Command::SelectEnd,

        // Movement
        KeyCode::Left if ctrl => Command::MoveWordLeft,
        KeyCode::Right if ctrl => Command::MoveWordRight,
        KeyCode::Left => Command::MoveLeft,
        KeyCode::Right => Command::MoveRight,
        KeyCode::Up => Command::MoveUp,
        KeyCode::Down => Command::MoveDown,
        KeyCode::Home => Command::Home,
        KeyCode::End => Command::End,
        KeyCode::PageUp => Command::PageUp,
        KeyCode::PageDown => Command::PageDown,

        // Editing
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
