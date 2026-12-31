# Novelist on the phone: design

Status: approved, being built in the order below. Lines marked **(proposed)**
were the builder's choices, approved with the rest.

## What it is and why

The author proofreads finished chapters away from the page they were written
on. The phone app is for reading them and marking what is wrong: sentences in
the wrong order, wrong wording, words that could go, parts nobody needs. The
fixing happens later, in Novelist on the laptop, with the marks shown on the
text.

## Goals

- The Raspberry Pi holds the originals. The laptop and the phone work from
  copies and catch up whenever they can reach it.
- Both work fully offline: writing on the laptop, reading and marking on the
  phone.
- Nothing piles up: every copy, queue and backup has a limit.
- Mark a passage as *Cut* or *Restructure*, with a note. In Novelist, one key
  shows the marks and hides them again.
- Only the laptop and the phone can reach the server, over Tailscale.

## Not in it

- Writing or changing text on the phone. Labels other than the two above.
- A second writing PC, accounts, the Play Store, an iPhone version.

## What would make it a failure

- A chapter lost or silently replaced.
- Novelist typing, starting or closing slower because of the network.
- Marks in view while writing without having asked for them.

## Languages

**Server: Rust (proposed).** Of the five languages in a test on a Raspberry
Pi 5 it used the least memory while idle (5 MB), which is what this server
does nearly all day. It also rules out the memory mistakes that could damage
an original, and Novelist's own chapter code can run on the Pi.
https://arxiv.org/html/2609.11932 (one author, one device)

**Phone: Rust for the core, Kotlin with Jetpack Compose for the screens
(proposed).** The core is the same code as on the laptop and the Pi, so the
offline rules exist once. Compose is what Google develops further, and it was
the lightest in a test on a Pixel 6: a 1.3 MB app using 54 MB of memory.
https://github.com/dunca/mobile-stack-benchmark (one developer, one phone)

Tried on the phone with a throwaway app (Android 16, Compose 1.12.1):

- Compose lets the app replace Android's selection menu with its own, through
  `LocalTextContextMenuToolbarProvider`.
- It reports the words selected but not where they are. So every word of a
  paragraph carries a hidden annotation with its paragraph and position, and
  the selection's ends are read from those. That was right for all six marks
  tried, from one word to nine paragraphs.
- The page is one scrolling column, not a lazy list: Compose doesn't promise
  a selection across list items that aren't on screen.
- The app took 131 MB of memory, far more than the 54 MB of the test above.
  To be looked into with the real app.

## Architecture

```
        laptop                   Raspberry Pi                phone
 ┌──────────────────┐       ┌──────────────────┐     ┌──────────────────┐
 │ Windows app      │       │ server           │     │ Compose screens  │
 │ page, keys, list │       │ originals, marks │     │ list, page       │
 ├──────────────────┤       │ backups          │     ├──────────────────┤
 │ core             │◄─────►├──────────────────┤◄───►│ bridge, core     │
 │ working copy     │       │ core             │     │ offline copy     │
 └──────────────────┘       └──────────────────┘     └──────────────────┘
   changes chapters           holds the originals       makes marks
   clears marks
```

**(proposed)** Everything stays in this repository:

```
novelist/
  core/      shared Rust: chapters, library, marks, sync, messages, safe saving
  windows/   Novelist, on top of core
  server/    the Pi's program, on top of core
  android/   the phone app's screens, in Kotlin
  bridge/    lets those screens use core; nothing to do with the network
  docs/
  target/    build output, not in Git
```

- Novelist and the server are both Rust, so they use `core` directly and need
  no bridge. The link between them is `core/src/wire.rs` (the messages) and
  `core/src/sync.rs` (the rules), `windows/src/sync.rs` (the background
  thread) and `server/src/main.rs` (listening).
- `core` knows nothing about Windows, Android or screens, and has no
  dependencies. The programs never use each other's code.
- Screens read only from the local copy, never from the network. So being
  offline is the normal case, not an error. Google's guide for offline apps
  advises the same: write locally first, then pass it on.
  https://developer.android.com/topic/architecture/data-layer/offline-first
- Server and apps share the message code, so they talk over a plain
  connection with short messages of our own instead of HTTP. That leaves out
  a web framework and its security updates, and a web page open on the
  laptop can't send the server requests it understands. Each message carries
  a version number, so an old app is told to update instead of guessing.

## Storage

**(proposed)** Plain files everywhere, as Novelist has now. No database: the
library is small, and an original stays readable in any editor even if every
program here is gone. All writes go to a temporary file first, then replace
the old one, so a power cut leaves the old or the new chapter, never half.

A chapter of 2,000 words is about 12 KB, so 1,000 chapters are about 12 MB.

| Where | What | Limit |
|---|---|---|
| Pi | Originals and open marks | Refuses new data under 500 MB free; the laptop keeps it and says so |
| Pi | 10 daily backups; unchanged chapters are shared between them, not copied | The oldest goes |
| Laptop | Working copy | 100 MB; the longest unopened go first |
| Laptop | 10 daily backups, as now | The oldest goes |
| Phone | Offline copy and own marks | 100 MB, same rule |
| Both | Not yet sent | Only the latest version of each chapter or mark |

- Something not yet sent is never removed to make room.
- What is deleted on the Pi disappears from the copies at their next sync.
- Leftover temporary files are cleaned up at every start.
- There is no log of actions that grows with use: a sync compares lists.
- On the phone the copy is in the app's private storage and left out of
  Google's cloud backup, so chapters don't end up elsewhere.

**The Pi runs on an SD card, and those fail.** The laptop's backups therefore
stay, so the originals never exist on that card alone. To spare the card, the
laptop sends a chapter when it is left, on focus loss, on close, and at most
once a minute while writing, not at every autosave.

## Sync

**(proposed)** Each device remembers the list of chapters, with a fingerprint
of each, as it was at its last sync. The next sync compares three lists:
then, here now, and on the Pi now.

- Changed only here: sent. Changed only there: fetched.
- Gone from one side and unchanged on the other: removed there too.
- Same text under another name: a rename, and its marks move along.
- Changed on both sides: **both are kept**, the second as an extra chapter
  named `Title (other version)`. With one writing laptop this shouldn't
  happen; it is the safety net.
- A working copy that is missing or empty is filled from the Pi. It never
  counts as "everything was deleted".
- Something is confirmed as sent only after the Pi has it safely on disk, so
  a dropped connection means sending it again, never losing it.

When it happens:

- **Laptop:** at launch, at the moments above, and when marks are shown. On
  close the window goes at once, and the program finishes sending in the
  background for at most 10 seconds.
- **Phone:** on opening, after a mark, and every few hours in the background,
  so a new chapter is there before going out. Tailscale must be on for this,
  but not for reading.

Marks are made only on the phone and cleared from either side. Clearing wins
over an old copy. The Pi remembers the last 1,000 cleared marks to be sure.

## Server

- One program on the Pi, started with it, without Docker.
- **(proposed)** It listens only on the Pi's Tailscale address and answers
  only the laptop's and the phone's. The laptop may change chapters; the
  phone may only read them and handle marks. Every path is checked.
- **(proposed)** Targets, to be measured on the Pi: under 5 MB of memory and
  no CPU use while idle.
- The Pi does other work too, which is never touched. The server should be
  stopped while something is timed there.

## Marks in Novelist

**(proposed)** **F3** shows or hides them (always hidden at launch),
**Ctrl+Down / Ctrl+Up** go to the next or previous, **Ctrl+Enter** clears the
one the caret is on.

```
                      The Fall

      She walked to the door. ▒Suddenly she▒      Restructure
      ▒suddenly stopped.▒ The rain had not        say it once
      let up since noon.
      ─It had been a wet year, the wettest─       Cut
      ─since the mill was built.─
```

- The note stands in the right margin, or at the bottom when that is too
  narrow. The page can be edited as usual meanwhile.
- Marks are never written into the chapter, so they can't end up in a copy
  for Inkstone.
- A mark holds the marked text and its paragraph number, and is found again
  by that text nearest to that paragraph. If the text was changed since, the
  mark shows at the start of the paragraph with the old text quoted, so a
  note is never silently lost.
- Without a server set in `%APPDATA%\Novelist\server.txt`, Novelist works as
  it does today and never uses the network. The budgets in `docs/design.md`
  stay as they are.

## Phone app

- Two screens: the list of books and chapters, and the page. It opens on the
  last chapter, where the reader left off.
- **(proposed)** Novelist's cream page, a serif font, at the phone's own text
  size.
- Selecting text, from a word to several paragraphs, opens a menu of our own
  with only **Cut**, **Restructure** and **Note**, in place of Android's. It
  is a light paper card with rounded corners and plain words in the page's
  serif font, without colours or lines through them: the author found those
  over the top. It sits above the selection, below it when there is no room,
  and at the bottom when the selection fills the screen.
- The selection and its handles are a warm brown, not Android's blue.
- On the page a mark has a soft highlight, with a line through a *Cut*, and
  its label and note in small italics under the paragraph. A note can stand
  alone, since "wrong word" is neither label. Tapping it edits or removes it.
- **(proposed)** Installed from the laptop by cable.

## Build rules

- **Tests are never in the source folders.** Each part has its own `tests/`
  next to its source: `core/tests/`, `windows/tests/` and so on. Android
  normally puts them under `src/`, so its build is pointed at
  `android/tests/` instead.
- **Comments stay in the code and never reach a build.** The Rust and Kotlin
  compilers leave them out. Release builds also strip debug information.
- **A build holds only what that program needs.** Each program lists its own
  libraries, so the server gets nothing from Windows or Android, and test
  libraries are never shipped. `core` has none at all.
- **(proposed)** Unused code is removed at build: by link-time optimisation in
  Rust, as Novelist does now, and by R8 on Android, which also drops unused
  parts of Compose and unused images and texts. The phone app is built only
  for the phone's own processor type (arm64).
- **(proposed)** CI fails when a test is in a source folder, a listed library
  isn't used, or a program passes its size limit: 3 MB for Novelist, as now,
  1 MB for the server and 5 MB for the phone app. The last two are targets
  until the first real builds are measured.

## Order of work

1. Try selecting and marking text in Compose, as a throwaway. Done.
2. Split off `core`. Novelist itself doesn't change.
3. The sync rules in `core`, tested without a network.
4. The server on the Pi, then Novelist syncing with it.
5. Reading on the phone. The author tries this before going on.
6. Marks on the phone, then marks in Novelist.

Tasks go in the GitHub issues, and each step gets its own PR. `docs/design.md`
changes with them: sync leaves its out-of-scope list, and "one user on one
PC" becomes one laptop, one phone and a Pi.

## Testing

- `core`: every sync case above, in random order and with the connection cut
  at each step. Afterwards nothing may be lost and all devices must agree.
- Storage: a long simulated year of writing, marking and deleting must end
  within the limits above, without leftover files.
- Server: refused devices, refused paths, a full disk.
- By hand: pulling the Pi's plug during a save, and a chapter and a mark
  travelling while the other device is off.
