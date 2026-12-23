# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [1.2.0] - 2026-12-24

### Added

- Ctrl+1 to 4 change the page's colour to cream, manuscript, newsprint or white, and the app remembers the choice (#60).

### Changed

- The page is cream instead of near-white, which is easier on the eyes; Ctrl+4 brings the old one back (#60).
- Backspace on an empty filter in the chapter list moves the highlight to the first row.
- The chapter's exact length stays shown when the mouse goes from it straight to another monitor, until the mouse is back on the page.

### Fixed

- When saving two files fails at once, both are retried instead of only one.

## [1.1.0] - 2026-12-23

### Added

- F1 shows a guide to every shortcut in place of the page or the chapter list; F1 or Esc goes back (#56).
- The open chapter's length shows faintly at the top left, as in *about eight thousand* characters without spaces; put the mouse over it for the exact number (#53).

### Fixed

- The mouse wheel no longer scrolls the hidden page while the chapter list is open (#56).

## [1.0.0] - 2026-12-21

### Added

- Each version is published as a GitHub release with `novelist.exe` and its changelog section (#24).
- `install.ps1` adds Novelist to the Start menu without admin rights, and `-Uninstall` removes it again (#23).
- The app has its own icon, an orange quill on navy, in the exe and on the taskbar (#23).
- Ctrl+Shift+C copies the whole chapter for pasting into Webnovel's Inkstone editor, keeping paragraphs, bold, italic and `* * *` scene breaks; elsewhere it pastes as plain text (#22).
- The app reopens on the chapter you last had open, with the caret and scroll position where you left them (#21).
- Delete in the chapter list deletes the highlighted chapter's file after you confirm with Enter (#20).
- Ctrl+Up and Ctrl+Down in the chapter list move the highlighted chapter, swapping the number prefixes of its file and its neighbour's (#20).
- F2 in the chapter list renames the highlighted chapter, renaming its file; an open chapter keeps saving to the new name (#20).
- Ctrl+Shift+N in the chapter list asks for a name and adds a new, empty book (#20).
- Ctrl+N in the chapter list asks for a title and adds a new chapter after the last one, then opens it (#20).
- Ctrl+O shows the book's chapters and the other books in place of the page; type to filter, use the arrows and Enter to open a chapter or switch book, and Esc to go back (#19).
- On the first launch each day the library is silently copied to `%APPDATA%\Novelist\backups\YYYY-MM-DD\`; the newest 10 backups are kept (#18).
- Chapters save themselves a second after you stop typing, and when the app loses focus or closes; a save never leaves a half-written file, even if the app is killed mid-write (#17).
- Chapters open from `NNN Title.md` Markdown files, with `*italic*`, `**bold**` and `* * *` scene breaks; the title comes from the file name (#16).
- Ctrl+Shift+D puts a scene break (`* * *`, centred) at the caret, splitting the paragraph there (#15).
- Ctrl+B and Ctrl+I toggle bold and italic on the selection, or at the caret for what you type next (#15).
- Typing with an IME (Japanese, Chinese and others): the text being composed shows underlined in place at the caret, the candidate list opens just below it, and the chosen text is typed in and undoes like normal typing (#14).
- The app opens full screen with no title bar or border, showing only the chapter title (from the file name) and its text in a centred column of about 70 characters (#13).
- Cut, copy and paste with Ctrl+X/C/V as plain text; pasting from Word or a browser gives one paragraph per line, without blank lines, indents or foreign formatting (#11).
- Undo with Ctrl+Z and redo with Ctrl+Y or Ctrl+Shift+Z; a run of typing or deleting undoes as one step (broken by a pause, a caret move or Enter), and the caret and selection come back with each step (#10).
- Typing, Enter, Backspace and Delete (Ctrl for a whole word); typing replaces the selection and continues the style of the text before it (#9).
- Select text with Shift and any navigation key, Ctrl+A, click and drag (scrolling at the top and bottom edges), Shift+click, double-click for a word and triple-click for a paragraph; a double- or triple-click drag extends by words or paragraphs (#9).
- A caret you move with the arrows, Ctrl+arrows by word, Home/End by visual line, Ctrl+Home/End and PgUp/PgDn; Up/Down keep the column across wrapped lines, and the view follows the caret (#8).
- The chapter text is drawn in a word-wrapped column with bold, italic and scene breaks, and scrolls smoothly with the mouse wheel (#7).

### Changed

- Replaced the Python/PySide6 app with a Rust app that opens an empty window (#1).

[Unreleased]: https://github.com/XSchils/novelist/compare/v1.2.0...HEAD
[1.2.0]: https://github.com/XSchils/novelist/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/XSchils/novelist/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/XSchils/novelist/releases/tag/v1.0.0
