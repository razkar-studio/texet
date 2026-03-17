# texet

A minimal CLI text editor written in Rust.

Features:
- Open/create files
- Edit text (modeless, micro/nano-like)
- Save / Save As
- Block selection (Shift + arrows)
- Copy / cut / paste (system clipboard when available, with internal fallback)
- Auto-close `()[]{}` and quotes, plus “skip over” existing closing delimiters
- Syntax highlighting (by file extension)

## Build

```bash
cargo build
```

## Run

Open an existing file:

```bash
cargo run -- path/to/file.rs
```

Start with an empty buffer:

```bash
cargo run
```

## Keybindings

- **Quit**: `Ctrl+Q` (if there are unsaved changes, press `Ctrl+Q` again to confirm)
- **Save**: `Ctrl+S` (prompts “Save as:” if the buffer has no filename)
- **Open**: `Ctrl+O` (opens a path prompt)
- **New buffer**: `Ctrl+N`
- **Move cursor**: Arrow keys, `Home`, `End`, `PageUp`, `PageDown`
- **Selection**: `Shift+Arrow keys`
- **Copy**: `Ctrl+C`
- **Cut**: `Ctrl+X`
- **Paste**: `Ctrl+V`
- **Undo / Redo**: `Ctrl+Z` / `Ctrl+Y`

Prompt mode:
- **Accept**: `Enter`
- **Cancel**: `Esc`
- **Backspace**: `Backspace`

## Clipboard

By default the editor is built with the `clipboard` feature enabled (via `arboard`) to integrate with the system clipboard when possible.

Disable it if you want a smaller build or if your target environment doesn’t support it:

```bash
cargo build --no-default-features
```

## Notes

- The editor uses the terminal’s **alternate screen** so it doesn’t trash your shell scrollback on exit.

