# Novelist design

Decisions and their reasons. The task list is not here: it lives in the
GitHub issues and milestones of https://github.com/XSchils/novelist.
When a decision changes, change it here in the same PR.

## What it is

A distraction-free Windows app for writing novels and webnovels. It shows
a full-screen page with the chapter title and its text, and nothing else.
Chapters get copied into Webnovel's Inkstone editor for publishing.

Two goals, in this order:

1. How writing feels.
2. How little it uses.

The previous Python/PySide6 version failed on goal 1. It had too many
features on screen, and everything distracted. Nothing from it carries
over, and its data was discarded.

## In scope

- Books hold chapters. There are no volumes.
- A chapter list overlay opens with one key, then jumps to a chapter or
  manages chapters and books.
  Ctrl+O opens it in place of the page (Esc or Ctrl+O closes it): the
  book's name, the filter being typed, then its chapters by number and
  after them the other books in italic. Typing keeps the rows holding
  every word typed (ignoring case, so `12` or `fall` both find
  `12  The Fall`); arrows move, Enter opens a chapter or shows a book's
  chapters. It opens on the current chapter, so Ctrl+O, Down, Enter is
  the next chapter. The list is read from disk each time it opens, so
  files changed outside the app show up.
  Managing happens in the same list, from the keyboard. An action that
  needs a name asks for it on the filter line; Enter does it, Esc drops
  the question, and a name Windows can't take (or one already used)
  shows why in its place. Ctrl+N makes `NNN Title.md` after the last
  chapter and opens it; Ctrl+Shift+N makes a book folder and shows it.
  F2 renames the highlighted chapter's file, keeping its number; it
  starts from the old title. Before a file is renamed the queued saves
  are written and waited for, so none recreates the old name, and the
  open chapter follows its file. Ctrl+Up/Down move the highlighted
  chapter by swapping its number with the neighbour's, through a
  temporary name so two chapters of one title can swap. No rename ever
  replaces another file. Delete asks first, then deletes the file for
  good (the daily backup holds it); deleting the open chapter leaves an
  empty page that saves nowhere.
- Formatting is limited to bold, italic and scene break (`* * *`),
  all from the keyboard. The Inkstone paste spike (#4) showed bold, italic
  and bold+italic survive a CF_HTML paste. Alignment does not, so the
  scene break is the literal text `* * *` and needs no styling.
  Ctrl+B/I toggle on the selection (off only if all of it has the style)
  or, at a caret, set the style typed next there until the caret moves.
  Ctrl+Shift+D splits the paragraph at the caret around a scene break,
  keeping the text before it as a paragraph only if there is some, so
  the caret always lands in a paragraph after the break. There is no toolbar.
- The chapter's length in characters, without whitespace, the title or
  scene breaks, faint at the top left of the screen and fixed there. It is
  the one stat allowed back in: it answers "is this chapter too long?"
  without leaving the page. To stay out of the way it is worded to the
  nearest thousand (*about eight thousand*, in digits from 20 up), so it
  doesn't flicker while typing; the mouse over it shows the exact number
  in ink. It has no target, warning, setting or key, and is hidden for an
  empty chapter, in the chapter list, and when it doesn't fit beside the
  column.
- F1 shows a guide to the shortcuts, grouped in two columns, in place of
  the page or the chapter list; F1 or Esc goes back to it as it was. With
  no menus or toolbar, nothing else in the app says what the keys are.
  Every other key (but Ctrl+1 to 4, below), click and scroll does nothing
  meanwhile, so text that can't be seen can't change. The table in `windows/src/keys.rs` is written by
  hand, so a new shortcut needs a line there.
- Ctrl+1 to 4 change the page's colour: cream (the default), manuscript
  (darker), newsprint (as dark, but hardly yellow) and white. A full
  screen of near-white is a lot of light, and glare gets in the way of
  goal 1. It works at once and silently, over the page, the chapter list
  and the guide. Each page in `windows/src/paper.rs` has its own ink, greys
  and highlight, as one set fades on a darker page; `windows/tests/paper.rs` checks
  their contrast. AltGr with a digit still types its character. There is
  no dark page, custom colour or switching by time of day.
- Autosave and daily backups run silently.
- Ctrl+Shift+C copies the whole chapter (not its title, which Inkstone
  takes in its own field) as CF_HTML and plain text together. The HTML is
  one `<p>` per paragraph with `<b>`/`<i>` around each styled run, a scene
  break as the text `* * *`, and no empty paragraphs, as in Markdown.

## Out of scope, on purpose

Story bible, stats (but for the chapter's length above), word goals,
streaks, heatmaps, version-history UI, toolbars, side panels, fonts to pick,
themes or colours beyond the four pages above, sync, accounts and any MCP/AI integration. Each one was a distraction last time. Adding one back
needs a reason tied to goal 1.

## Stack

- **Rust**, with the Win32 API through the `windows` crate.
  **Direct2D + DirectWrite** draw and lay out text.
  - Windows does the shaping, font fallback, ClearType and IME, so the
    app ships no font engine or GPU stack. That gives the smallest exe
    and the lowest RAM.
  - Rejected: winit + cosmic-text, which bundles its own text engine and
    is heavier. Rejected: egui, which redraws every frame and has no rich
    text editing. Rejected: Tauri, which needs a webview, so it is not
    pure Rust and is heavy.
  - The cost is that the app is Windows-only. That's fine: it's for one
    user on one PC.
- **Software render target** (`D2D1_RENDER_TARGET_TYPE_SOFTWARE`). The
  DirectWrite spike (#5) measured the hardware target loading the NVIDIA
  driver: it woke the discrete GPU and added 230-550 ms to startup and
  about 30 MB of working set. The software target reached the first frame
  in 80-100 ms and drew a keystroke in under 4 ms (median), well inside a
  frame. If a frame ever gets close to 16 ms (say on a 4K screen), redraw
  only the changed paragraph before reaching for the GPU.
- **Editor model:** `Vec<Paragraph>`. Each paragraph is a `String` plus
  bold/italic runs and a kind (normal or scene break). There is one
  cached `IDWriteTextLayout` per paragraph, rebuilt only when that
  paragraph or the column width changes, and only visible paragraphs
  are drawn. Chapters are a few thousand words, so a rope isn't needed.
  Positions are (paragraph, byte offset) on a char boundary; a bad one
  panics rather than clamping, since clamping would hide bugs that corrupt
  text. A scene break holds no text: merging into one drops the break, and
  typing into one turns it back into a normal paragraph.
- **Scrolling** keeps an anchor (top paragraph plus an offset into it)
  instead of a pixel position, so only paragraphs near the view are ever
  laid out and no total height is needed. The document's end can rise to
  the middle of the view. The mouse wheel eases out over about 150 ms on a
  10 ms timer that stops when it arrives. Text is drawn at whole device
  pixels, and lines use uniform spacing so a fallback font (CJK, say) can't
  make one line taller. Measured on a 10k-word chapter at 1920x991, 120 dpi
  (#7): a scroll frame takes 4.5 ms median and under 10 ms at p95.
- **Page:** a borderless popup window covering the whole main screen,
  taskbar included, so there is no title bar or chrome to look at (Alt+F4
  closes it). It is sized by hand, not maximised: a maximised one keeps its
  old size when the resolution drops. The column is at most 680 DIPs,
  about 70 characters of Georgia at 20 DIPs with 1.5 line height, centred,
  with three lines of margin above and below. The chapter title sits above
  the first paragraph, centred and 1.6 times larger, and scrolls with the
  text.
- **Caret:** a position plus an "upstream" flag, so at a wrap point it can
  sit at the end of the line above (after End) instead of the start of the
  next. Home/End, Up/Down and PgUp/PgDn work on visual lines by hit-testing
  the paragraph's layout; Up/Down keep aiming for the x they started from.
  The caret is steady, not blinking: a blink timer would break the 0% idle
  CPU budget. Moves that leave the caret off screen scroll just enough to
  show it, or centre it after a jump of more than a few screens.
- **Selection** is an anchor plus the caret, so Shift with any move
  extends it. A double- or triple-click selects a word or paragraph, and
  dragging on from there extends by whole words or paragraphs, as in Word.
  A drag in the top or bottom margin autoscrolls. Typing replaces the
  selection and takes the style of the text before it. An edit drops only
  the layouts of the paragraphs it touched.
- **Undo** keeps, per step, only the paragraphs the edit touched, as they
  were on the side the document isn't showing, plus the selection on both
  sides, not a copy of the chapter,
  so history stays small. Typing, and Backspace/Delete from a caret, each
  group into one step until a pause of 1 s, a caret move or Enter. Undo
  restores the selection from before the step; for a grouped deletion
  that is the caret where it started. Any edit (formatting too) goes
  through the same path, so it is undoable. History is unbounded for now.
- **Clipboard:** Ctrl+X/C/V carry plain text (CF_UNICODETEXT) only, so
  no foreign formatting reaches the page. A pasted line becomes a
  paragraph; blank lines, indents, tabs and control characters are
  dropped, as Word and browsers add them as layout, not text. A one-line
  paste keeps its edge spaces, since it may land mid-sentence. Copy joins
  paragraphs with line breaks and writes a scene break as `* * *`. Cut
  deletes only once the copy succeeded. Paste and cut are undo steps of
  their own.
- **IME:** IMM32 first. Move to TSF only if IMM32 falls short. The
  composition string is put into the document itself while it is typed,
  underlined and outside undo, so wrapping, scrolling and the caret work
  as for real text. The clause being converted shows as the selection.
  The paragraph is put back as it was before the result is typed in as an
  ordinary (undoable, grouped) edit, so a cancelled composition leaves no
  trace. The candidate list is placed below the composition's line. A
  click, a key the IME didn't take or focus loss first asks the IME to
  finish the composition.
- **Rendering is event-driven:** nothing redraws without input, so idle
  CPU is 0%.

## Storage

- Library: `%APPDATA%\Novelist\library\<Book>\NNN Title.md`. The old
  `%APPDATA%\Novelist\novelist.db` is left alone and ignored.
- Markdown subset: paragraphs are separated by a blank line, with
  `*italic*`, `**bold**` and `* * *` for scene breaks. Literal `*` and
  `\` are escaped with a backslash. The `NNN` prefix sets the order.
  Markers are written at each style change (`**` where bold flips, `*`
  where italic does), so they can stack as `***` and need no nesting;
  reading toggles on each unescaped run of asterisks. That round-trips
  every style exactly, at the cost of strict CommonMark flanking rules.
  Markdown has no empty paragraph, so empty ones aren't written. Reading
  follows Markdown for hand edits: lines of one paragraph join with a
  space, CRLF and a BOM are fine, and any line of three or more `*` is a
  scene break.
- Plain files rather than SQLite: chapters stay readable in any editor,
  and backups are just copies. It also saves about 1 MB of exe.
- Saves are atomic (temp file, then rename) and run on a background
  thread. They happen about 1 s after typing stops, and on chapter
  switch, focus loss and close. Only a chapter whose Markdown changed is
  written. A failed write (a sync tool holding the file, say) is retried
  every second, and once more on close, which waits for the queued saves.
  A chapter file that exists but can't be read opens empty and is never
  saved over, so a read error can't turn into lost text.
- `%APPDATA%\Novelist\state.txt` holds the open chapter's path, caret and
  scroll anchor, written through the saver on focus loss and close. Launch
  opens that chapter (when no file is named on the command line and it
  still exists) on the same spot, pulled back inside the text if the file
  was edited elsewhere. The book is the chapter's folder, so an empty page
  remembers nothing.
- `%APPDATA%\Novelist\paper.txt` holds the chosen page's index, written when
  it changes. It is apart from `state.txt`, which an empty page doesn't
  write. A missing or damaged file means cream.
- Backups: on the first launch each day, the library is copied to
  `%APPDATA%\Novelist\backups\YYYY-MM-DD\`. The newest 10 are kept.
  The copy goes to a `.tmp` folder that is renamed when done, so a copy
  cut off by a crash is redone on the next launch.

## Icon and install

- In `windows/`, `assets/novelist.res` is `assets/novelist.ico` as a compiled resource.
  `build.rs` passes it to link.exe, which takes .res files directly. That
  needs no rc.exe (Windows SDK) and no build dependency such as
  `embed-resource`. A new icon needs a new .res, made once with rc.exe from
  the line `1 ICON "novelist.ico"`.
- `install.ps1` copies the exe to `%LOCALAPPDATA%\Programs\Novelist` and
  adds a shortcut in the user's Start menu, so there's no admin and no
  installer. Copying keeps the shortcut working after `cargo clean` and lets
  a rebuild happen while the app is open.

## Budgets

CI enforces the exe size and runs a headless benchmark (`windows/tests/budget.rs`,
release build): 1,000 edits to a 10k-word chapter through the model,
history and layout, each with a screenful laid out. It fails when an
edit's p99 passes one frame or memory passes the limits below. Without
Direct2D loaded those memory limits are loose, so they catch big leaks
(say a chapter copy per undo step) rather than small growth. Idle CPU and
cold start need the window, so they are measured by hand.
`release.yml` doesn't repeat these checks, so tag only commits on `main`,
which have passed them.

Measured for v1.0.0 (release build, full-screen window at 120 dpi, a
10k-word chapter open):

- Release exe: 3 MB or less. Measured 530 KB.
- Idle CPU: 0%. Measured 0 ms of CPU time over 10 s once the window had
  settled.
- Memory with a 10k-word chapter open: private working set (what Task
  Manager shows) under 25 MB, total working set under 40 MB. Measured
  20 MB private bytes (an upper bound on the private working set) and a
  35 MB working set. About 15 MB of that is shared system DLLs, and the
  software back buffer grows with the window size. The earlier 30 MB
  total was not reachable with Direct2D loaded.
- Cold start to first frame: under 150 ms. Measured about 50 ms from
  process start to the window showing (warm file cache).
- Keystroke to frame: under one frame at 60 Hz. The benchmark measured
  a 73 µs median and a 0.7 ms p99 per edit.

## Conventions

- **Folders:** one at the top per program or library, each with its own
  `src/` and `tests/`. The Windows app is `windows/`. `core/` is what every
  device shares: chapters, the library, backups and saving. The phone app and
  its server (`docs/phone.md`) get `android/`, `bridge/` and `server/`.
  - Everything may use `core`. It uses nothing else, has no dependencies and
    knows nothing about Windows. The programs never use each other's code:
    what two of them need goes in `core`.
  - A new feature gets its own file, not a new top folder. The root holds
    only what is about the whole project, so it has no program of its own.
  - Build output goes in `target/`, which Git ignores.
- Tests go only in a `tests/` folder next to `src/`, never in `src/` (no
  inline `#[cfg(test)]` modules); CI checks it. The code under test is
  exposed through `windows/src/lib.rs`, which re-exports `core`, and
  `main.rs` stays thin.
- Every change goes through a PR that passes CI: fmt, clippy
  `-D warnings`, tests (core's on Linux too), release build, unused
  dependencies, `cargo deny`, and the budgets.
  A ruleset on `main` (no bypass, admins included) enforces this: it
  blocks direct pushes, force-pushes and deletion, and needs the `ci` check.
  CI also runs weekly so new RustSec advisories surface on an idle repo.
  Releases are cut by `release.yml` from a `v*` tag.
- Every user-facing change gets a CHANGELOG.md entry
  ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/)) in the same
  PR, referencing the issue number.
