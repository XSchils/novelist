#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use novelist::caret::{Caret, Move, Selection, Unit, around, highlight};
use novelist::chapter;
use novelist::count;
use novelist::document::{Document, Format, Pos, Style, cf_html, clean_paste};
use novelist::history::{Group, History};
use novelist::ime::Composition;
use novelist::keys;
use novelist::layout::{FONT_SIZE, LINE, Layouts, NOTE_SIZE};
use novelist::library::{Ask, Item, Moves, Picker};
use novelist::paper::{self, PAPERS};
use novelist::save::Saver;
use novelist::scroll::{GAP, Scroll};
use novelist::state::Spot;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    ValidateRect,
};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};
use windows_numerics::Vector2;

/// Widest text column, in DIPs: about 70 characters of the body font.
const COLUMN: f32 = 680.0;
/// Space above and below the text, and the least beside it, in DIPs.
const MARGIN: f32 = 3.0 * LINE;
/// Direct2D's form of a 0xRRGGBB colour.
fn rgb(c: u32) -> D2D1_COLOR_F {
    let [_, r, g, b] = c.to_be_bytes().map(|v| v as f32 / 255.0);
    D2D1_COLOR_F { r, g, b, a: 1.0 }
}
/// The length's top-left corner, in DIPs.
const NOTE: (f32, f32) = (30.0, 18.0);
const SCROLL_TIMER: usize = 1;
const DRAG_TIMER: usize = 2;
/// Fires once typing has paused for a second.
const SAVE_TIMER: usize = 3;
/// Not imported from Win32_System_Ole, which would be the only use of that feature.
const CF_UNICODETEXT: u32 = 13;
/// Likewise for Win32_UI_Controls.
const WM_MOUSELEAVE: u32 = 0x02A3;

struct App {
    hwnd: HWND,
    d2d: ID2D1Factory,
    rt: Option<(ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1SolidColorBrush)>,
    doc: Document,
    layouts: Layouts,
    scroll: Scroll,
    sel: Selection,
    history: History,
    /// While the left button is down: what it selects by, and the unit first clicked.
    drag: Option<(Unit, (Pos, Pos))>,
    /// The pointer during a drag, in view DIPs.
    mouse: (f32, f32),
    /// A UTF-16 high surrogate waiting for its WM_CHAR partner.
    surrogate: u16,
    /// Click count (1-3), time and pixel position of the last click.
    clicks: (usize, i32, i32, i32),
    /// Wheel distance not yet scrolled, in DIPs.
    pending: f32,
    title: String,
    /// The title's layout and the space it takes above paragraph 0.
    heading: Option<(IDWriteTextLayout, f32)>,
    /// The IME composition being typed, shown inline.
    ime: Option<Composition>,
    /// Ctrl+B/I at a caret: the style typed next there.
    typing: Option<(Pos, Style)>,
    /// Where the chapter saves; `None` when there is no file or it couldn't be read.
    path: Option<PathBuf>,
    /// The Markdown last saved (or loaded), so an unchanged chapter isn't rewritten.
    saved: String,
    saver: Saver,
    /// The chapter list, while it is open (Ctrl+O).
    list: Option<Picker>,
    /// The guide to the shortcuts is open (F1), over the page or the list.
    guide: bool,
    /// The page's colours (Ctrl+1 to 4), as an index into [`PAPERS`].
    paper: usize,
    /// The right edge of the corner that shows the chapter's length, in DIPs; 0 while hidden.
    corner: f32,
    /// The mouse is over that corner.
    hover: bool,
}

impl App {
    /// DIPs per device pixel.
    fn scale(&self) -> f32 {
        96.0 / unsafe { GetDpiForWindow(self.hwnd) } as f32
    }

    /// Client size in DIPs.
    fn view(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut rc) };
        (rc.right as f32 * self.scale(), rc.bottom as f32 * self.scale())
    }

    /// Space above paragraph `i`'s text inside its block: the title's, for paragraph 0.
    fn head(&self, i: usize) -> f32 {
        self.heading.as_ref().filter(|_| i == 0).map_or(0.0, |h| h.1)
    }

    /// Paragraph `i`'s height with the title, without the gap below.
    fn tall(&mut self, i: usize) -> f32 {
        self.layouts.get(&self.doc, i).1 + self.head(i)
    }

    /// The text column's left edge, in view DIPs.
    fn column_x(&self) -> f32 {
        ((self.view().0 - self.layouts.width()) / 2.0).max(0.0)
    }

    /// Moves `delta` DIPs and returns how far it really moved.
    fn scroll_by(&mut self, delta: f32) -> f32 {
        let (view, head) = (self.view().1, self.head(0));
        let (doc, layouts) = (&self.doc, &mut self.layouts);
        let n = doc.paragraphs().len();
        self.scroll
            .scroll_by(delta, view, n, |i| layouts.get(doc, i).1 + if i == 0 { head } else { 0.0 })
    }

    fn resize(&mut self) {
        // Rebuilt at the new size on the next paint.
        self.rt = None;
        self.layouts.set_width((self.view().0 - 2.0 * MARGIN).clamp(100.0, COLUMN));
        self.retitle();
        self.scroll_by(0.0);
        self.invalidate();
    }

    /// Lays out the chapter title at the column width.
    fn retitle(&mut self) {
        self.heading = Some(
            self.layouts
                .title(&self.title)
                .map(|(l, h)| (l, h + 2.0 * LINE))
                .expect("DirectWrite layout"),
        );
    }

    /// Ctrl+O: opens the chapter list on the current chapter's book, or the
    /// library's first book when there is none.
    fn open_list(&mut self) {
        let book = self.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
        let mut list = Picker::new(appdata().join("library"), book, self.path.as_deref());
        if list.book.is_none() {
            list.choose();
        }
        self.list = Some(list);
        self.invalidate();
    }

    /// A key while the list is open: arrows move, Esc and Ctrl+O close, and
    /// Ctrl+N and Ctrl+Shift+N ask for a new chapter's or book's name, F2
    /// for the highlighted chapter's new title, Ctrl+Up/Down move it and
    /// Delete asks to delete it. Esc drops a question.
    fn list_key(&mut self, vk: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let page = ((self.view().1 - 2.0 * MARGIN) / LINE) as isize;
        let Some(list) = &mut self.list else { return false };
        list.error = None;
        match (vk, ctrl) {
            (VK_ESCAPE, _) if list.ask.is_some() => list.ask = None,
            (VK_ESCAPE, _) | (VK_O, true) => self.list = None,
            _ if list.ask.is_some() => return false,
            (VK_N, true) if shift => list.ask(Ask::NewBook),
            (VK_N, true) if list.book.is_some() => list.ask(Ask::NewChapter),
            (VK_F2, _) => _ = list.chapter().map(|p| list.ask(Ask::Rename(p))),
            (VK_DELETE, _) => _ = list.chapter().map(|p| list.ask(Ask::Delete(p))),
            (VK_UP, true) => return self.act(|l| l.shift(-1).map(|m| (m, None))),
            (VK_DOWN, true) => return self.act(|l| l.shift(1).map(|m| (m, None))),
            (VK_UP, _) => list.step(-1),
            (VK_DOWN, _) => list.step(1),
            (VK_PRIOR, _) => list.step(-page),
            (VK_NEXT, _) => list.step(page),
            (VK_HOME, true) => list.step(isize::MIN),
            (VK_END, true) => list.step(isize::MAX),
            _ => return false,
        }
        self.invalidate();
        true
    }

    /// A typed character while the list is open: types the filter or the
    /// name asked for, and Enter answers or opens the highlighted chapter or
    /// book. Enter comes here rather than as a key so its WM_CHAR can't land
    /// in the chapter just opened.
    fn list_char(&mut self, text: &str) {
        let Some(list) = &mut self.list else { return };
        list.error = None;
        let asking = list.ask.is_some();
        let mut s = if asking { list.name.clone() } else { list.query.clone() };
        match text {
            "\r" if asking => {
                self.act(Picker::answer);
                return;
            }
            "\r" => {
                if let Some(path) = list.choose() {
                    self.list = None;
                    self.open(path);
                }
                return self.invalidate();
            }
            "\x08" => _ = s.pop(),
            "\x7f" => s.clear(),
            t if t.chars().any(char::is_control) => {}
            t => s += t,
        }
        match asking {
            true => list.name = s,
            false if s != list.query => list.set_query(s),
            false => {}
        }
        self.invalidate();
    }

    /// Does an action on the list's files, then opens the chapter it made or
    /// shows why it failed.
    fn act(&mut self, f: impl FnOnce(&mut Picker) -> io::Result<(Moves, Option<PathBuf>)>) -> bool {
        self.flush();
        let Some(list) = &mut self.list else { return false };
        let done = f(list);
        if let Ok((moves, _)) = &done {
            self.follow(moves);
        }
        // The saver retrying a failed save is gone, so write the chapter again
        // (unless it was never written, so an empty page makes no file).
        if self.path.as_ref().is_some_and(|p| p.exists()) {
            self.saved.clear();
            self.save();
        }
        match done {
            Ok((_, Some(path))) => {
                self.list = None;
                self.open(path);
            }
            Ok(_) => {}
            Err(e) => self.list.as_mut().unwrap().error = Some(e.to_string()),
        }
        self.invalidate();
        true
    }

    /// Saves now and waits for every queued save, so none lands on a file
    /// about to be renamed or deleted.
    fn flush(&mut self) {
        self.save();
        self.saver = Saver::default();
    }

    /// Keeps the open chapter on its file through renames, or empties the
    /// page when it was deleted.
    fn follow(&mut self, moves: &Moves) {
        match moves.iter().find(|(from, _)| self.path.as_ref() == Some(from)) {
            Some((_, Some(to))) => {
                (self.title, self.path) = (title(to), Some(to.clone()));
                self.retitle();
            }
            Some((_, None)) => self.load(None),
            None => {}
        }
    }

    /// Saves this chapter and opens the one at `path` at its start.
    fn open(&mut self, path: PathBuf) {
        if self.path.as_ref() == Some(&path) {
            return;
        }
        self.save();
        self.load(Some(path));
    }

    /// Shows the chapter at `path` (or an empty page) at its start.
    fn load(&mut self, path: Option<PathBuf>) {
        self.release();
        let (title, doc, path) = read(path);
        self.saved = chapter::to_markdown(&doc);
        (self.title, self.doc, self.path) = (title, doc, path);
        self.layouts.clear();
        self.retitle();
        (self.scroll, self.sel, self.history) = Default::default();
        (self.typing, self.pending) = (None, 0.0);
        self.invalidate();
    }

    fn wheel(&mut self, notches: f32) {
        // The page is hidden, so it stays where it was.
        if self.guide || self.list.is_some() {
            return;
        }
        let mut lines = 3u32;
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                Some(&mut lines as *mut u32 as _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        // WHEEL_PAGESCROLL (u32::MAX): one screen per notch.
        let step =
            if lines == u32::MAX { self.view().1 - 2.0 * MARGIN } else { lines as f32 * LINE };
        let idle = self.pending == 0.0;
        self.pending -= notches * step;
        if idle {
            self.tick();
            if self.pending != 0.0 {
                unsafe { SetTimer(Some(self.hwnd), SCROLL_TIMER, 10, None) };
            }
        }
    }

    /// One animation step: covers part of the pending distance, easing out.
    // ponytail: frames are paced by WM_TIMER (~64 Hz); a vsync-paced loop if it ever looks uneven.
    fn tick(&mut self) {
        let step = if self.pending.abs() < 1.0 { self.pending } else { self.pending * 0.35 };
        let moved = self.scroll_by(step);
        self.pending = if moved == step { self.pending - step } else { 0.0 };
        if self.pending == 0.0 {
            unsafe { _ = KillTimer(Some(self.hwnd), SCROLL_TIMER) };
        }
        self.invalidate();
    }

    /// Handles a navigation key, with Shift extending the selection, Ctrl+A,
    /// undo/redo, the clipboard and formatting; false for any other key.
    /// Ctrl+1 to 4 change the page's colours wherever they are pressed. While
    /// the guide is open every other key but F1 and Esc, which close it, does
    /// nothing.
    fn key(&mut self, vk: VIRTUAL_KEY) -> bool {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        // Windows reports AltGr as Ctrl+Alt, and AltGr with a digit types a character.
        let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;
        let digit = vk.0.wrapping_sub(VK_1.0) as usize;
        if ctrl && !alt && digit < PAPERS.len() {
            self.paper = digit;
            self.keep(paper_file(), digit.to_string());
            self.invalidate();
            return true;
        }
        if vk == VK_F1 || self.guide {
            if matches!(vk, VK_F1 | VK_ESCAPE) {
                self.release();
                self.guide = !self.guide;
                self.invalidate();
            }
            return true;
        }
        if self.list.is_some() {
            return self.list_key(vk, ctrl, shift);
        }
        match (vk, ctrl) {
            (VK_O, true) => self.open_list(),
            (VK_LEFT, false) => self.navigate(Move::Left, shift),
            (VK_RIGHT, false) => self.navigate(Move::Right, shift),
            (VK_LEFT, true) => self.navigate(Move::WordLeft, shift),
            (VK_RIGHT, true) => self.navigate(Move::WordRight, shift),
            (VK_HOME, false) => self.navigate(Move::LineStart, shift),
            (VK_END, false) => self.navigate(Move::LineEnd, shift),
            (VK_HOME, true) => self.navigate(Move::DocStart, shift),
            (VK_END, true) => self.navigate(Move::DocEnd, shift),
            (VK_UP, _) => self.navigate(Move::Up, shift),
            (VK_DOWN, _) => self.navigate(Move::Down, shift),
            (VK_PRIOR, _) => self.page(Move::Up, shift),
            (VK_NEXT, _) => self.page(Move::Down, shift),
            (VK_DELETE, _) => self.erase(if ctrl { Move::WordRight } else { Move::Right }),
            (VK_Z, true) => self.undo(shift),
            (VK_Y, true) => self.undo(true),
            (VK_C, true) if shift => _ = self.copy_chapter(),
            (VK_C, true) => _ = self.copy(),
            (VK_X, true) => {
                if self.copy() {
                    self.edit("", None);
                }
            }
            (VK_V, true) => {
                let text = clipboard(self.hwnd).map_or(String::new(), |t| clean_paste(&t));
                if !text.is_empty() {
                    self.edit(&text, None);
                }
            }
            (VK_B, true) => self.format(Format::Bold),
            (VK_I, true) => self.format(Format::Italic),
            (VK_D, true) if shift => self.change(None, |doc, sel| {
                sel.replace("", doc);
                *sel = Selection::at(Caret::at(doc.insert_scene_break(sel.caret.pos)));
            }),
            (VK_A, true) => {
                self.sel = Selection::at(Caret::default());
                self.sel.apply(Move::DocEnd, true, &self.doc, &mut self.layouts);
                self.invalidate();
            }
            _ => return false,
        }
        true
    }

    fn navigate(&mut self, mv: Move, extend: bool) {
        self.sel.apply(mv, extend, &self.doc, &mut self.layouts);
        self.reveal();
    }

    /// A typed UTF-16 unit: text, Enter or Backspace (Ctrl+Backspace by word).
    fn char(&mut self, unit: u16) {
        if self.guide {
            return;
        }
        let text = match unit {
            _ if self.list.is_some() && (unit < 0x20 || unit == 0x7F) => {
                String::from_utf16_lossy(&[unit])
            }
            0x0D => return self.edit("\n", None),
            0x08 => return self.erase(Move::Left),
            0x7F => return self.erase(Move::WordLeft),
            0xD800..=0xDBFF => return self.surrogate = unit,
            0xDC00..=0xDFFF => String::from_utf16_lossy(&[self.surrogate, unit]),
            // Other control characters come from Ctrl+key shortcuts.
            ..0x20 => return,
            _ => String::from_utf16_lossy(&[unit]),
        };
        if self.list.is_some() {
            return self.list_char(&text);
        }
        self.edit(&text, Some(Group::Typing));
    }

    /// WM_IME_COMPOSITION: types the result in, then shows what is still
    /// being composed at the caret.
    fn compose(&mut self, flags: u32) {
        if self.guide {
            return;
        }
        unsafe {
            let himc = ImmGetContext(self.hwnd);
            // ponytail: the list takes only the result, so what is being composed
            // doesn't show; show it inline if filtering by IME text gets used.
            if self.list.is_some() {
                if flags & GCS_RESULTSTR.0 != 0 {
                    self.list_char(&ime_text(himc, GCS_RESULTSTR));
                }
                let _ = ImmReleaseContext(self.hwnd, himc);
                return;
            }
            if flags & GCS_RESULTSTR.0 != 0 {
                let text: String =
                    ime_text(himc, GCS_RESULTSTR).chars().filter(|c| !c.is_control()).collect();
                self.end_composition();
                if !text.is_empty() {
                    self.edit(&text, Some(Group::Typing));
                }
            }
            if flags & GCS_COMPSTR.0 != 0 {
                let text = ime_text(himc, GCS_COMPSTR);
                if text.is_empty() {
                    self.end_composition();
                } else {
                    if self.ime.is_none() {
                        // Composing replaces the selection, as typing does.
                        if self.sel.range().0 != self.sel.range().1 {
                            self.edit("", None);
                        }
                        self.release();
                        self.ime = Some(Composition::new(&self.doc, self.sel.caret.pos));
                    }
                    let attrs = ime_bytes(himc, GCS_COMPATTR);
                    let cursor = ImmGetCompositionStringW(himc, GCS_CURSORPOS, None, 0).max(0);
                    let c = self.ime.as_ref().unwrap();
                    self.sel =
                        c.show(&mut self.doc, &mut self.layouts, &text, &attrs, cursor as usize);
                    self.reveal();
                    self.place_candidates(himc);
                }
            }
            let _ = ImmReleaseContext(self.hwnd, himc);
        }
    }

    /// Takes the composition back out of the document.
    fn end_composition(&mut self) {
        if let Some(c) = self.ime.take() {
            self.sel = c.restore(&mut self.doc, &mut self.layouts);
            self.reveal();
        }
    }

    /// Puts the IME's candidate list just below the composition's selected
    /// clause (or caret), keeping the line itself uncovered.
    fn place_candidates(&mut self, himc: HIMC) {
        let Some(top) = self.caret_top() else { return };
        let (_, cy) = self.sel.caret.point(&self.doc, &mut self.layouts);
        let (sx, sy) = Caret::at(self.sel.range().0).point(&self.doc, &mut self.layouts);
        let s = self.scale();
        let y = top - cy + sy;
        let x = ((self.column_x() + sx) / s) as i32;
        let (t, b) = ((y / s) as i32, ((y + LINE) / s).ceil() as i32);
        unsafe {
            let _ = ImmSetCompositionWindow(
                himc,
                &COMPOSITIONFORM {
                    dwStyle: CFS_POINT,
                    ptCurrentPos: POINT { x, y: t },
                    rcArea: RECT::default(),
                },
            );
            let _ = ImmSetCandidateWindow(
                himc,
                &CANDIDATEFORM {
                    dwIndex: 0,
                    dwStyle: CFS_EXCLUDE,
                    ptCurrentPos: POINT { x, y: b },
                    rcArea: RECT { left: x, top: t, right: x + 1, bottom: b },
                },
            );
        }
    }

    /// Delete or Backspace: removes the selection, or else up to where `mv` goes.
    fn erase(&mut self, mv: Move) {
        let caret = self.sel.range().0 == self.sel.range().1;
        if caret {
            self.sel.apply(mv, true, &self.doc, &mut self.layouts);
        }
        self.edit("", caret.then_some(Group::Deleting));
    }

    /// The style Ctrl+B/I set for the caret, if it hasn't moved since.
    fn typing(&self) -> Option<Style> {
        let (s, e) = self.sel.range();
        self.typing.filter(|(p, _)| (s, e) == (*p, *p)).map(|(_, style)| style)
    }

    /// Ctrl+B/I: toggles `f` on the selection, or at a caret for what is typed next.
    fn format(&mut self, f: Format) {
        let (s, e) = self.sel.range();
        if s == e {
            let mut style = self.typing().unwrap_or(self.sel.style(&self.doc));
            *f.of(&mut style) ^= true;
            self.typing = Some((s, style));
        } else {
            self.change(None, |doc, _| doc.toggle_format(s, e, f));
        }
    }

    /// Replaces the selection with `text` as an undo step that may join `group`.
    fn edit(&mut self, text: &str, group: Option<Group>) {
        let typing = self.typing();
        self.change(group, |doc, sel| {
            let style = typing.unwrap_or(sel.style(doc));
            sel.replace_as(text, style, doc);
        });
    }

    /// Runs `edit` as an undo step that may join `group` (see `History::change`).
    fn change(&mut self, group: Option<Group>, edit: impl FnOnce(&mut Document, &mut Selection)) {
        // A drag's start may no longer exist.
        self.release();
        self.typing = None;
        let start = self.sel.range().0.para;
        let (doc, layouts, sel) = (&mut self.doc, &mut self.layouts, &mut self.sel);
        self.history.change(doc, layouts, sel, group, Instant::now(), edit);
        self.settle(start);
        self.dirty();
    }

    /// Restarts the countdown to a save, so it runs a second after typing stops.
    fn dirty(&self) {
        unsafe { SetTimer(Some(self.hwnd), SAVE_TIMER, 1000, None) };
    }

    /// Saves the chapter in the background if it changed since the last save.
    fn save(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), SAVE_TIMER) };
        let Some(path) = &self.path else { return };
        let md = chapter::to_markdown(&self.doc);
        if md != self.saved {
            self.saver.save(path.clone(), md.clone());
            self.saved = md;
        }
    }

    /// Queues the open chapter, caret and scroll position for the next launch.
    fn remember(&self) {
        let Some(path) = self.path.clone() else { return };
        let spot = Spot { path, caret: self.sel.caret, scroll: self.scroll };
        self.keep(state_file(), spot.to_text());
    }

    /// Writes one of the app's own small files in the background.
    fn keep(&self, file: PathBuf, text: String) {
        file.parent().map(std::fs::create_dir_all);
        self.saver.save(file, text);
    }

    /// Puts the selection on the clipboard as plain text. False when there is
    /// none or the clipboard is busy, so Ctrl+X then deletes nothing.
    fn copy(&self) -> bool {
        let (s, e) = self.sel.range();
        s != e && put_clipboard(self.hwnd, &[(CF_UNICODETEXT, utf16(&self.doc.text(s, e)))])
    }

    /// Ctrl+Shift+C: the whole chapter as CF_HTML (for Inkstone, keeping bold
    /// and italic) and as plain text for anything else.
    fn copy_chapter(&self) -> bool {
        let text = utf16(&self.doc.text(Pos::default(), self.doc.end()));
        let html = cf_html(&self.doc.html()).into_bytes().into_iter().chain([0]).collect();
        let cf_html = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
        put_clipboard(self.hwnd, &[(cf_html, html), (CF_UNICODETEXT, text)])
    }

    /// Ctrl+Z, or with `redo` Ctrl+Y and Ctrl+Shift+Z.
    fn undo(&mut self, redo: bool) {
        self.release();
        let (doc, layouts, sel) = (&mut self.doc, &mut self.layouts, &mut self.sel);
        if let Some(start) = self.history.undo(redo, doc, layouts, sel) {
            self.settle(start);
            self.dirty();
        }
    }

    /// After paragraphs from `start` on changed: the view's top paragraph may
    /// be gone, so it moves up to `start` and reveal() scrolls back to the caret.
    fn settle(&mut self, start: usize) {
        if self.scroll.para > start {
            self.scroll = Scroll { para: start, offset: 0.0 };
        }
        self.reveal();
    }

    /// PgUp/PgDn: moves the caret a screen of lines and the view along with it.
    fn page(&mut self, mv: Move, extend: bool) {
        let lines = ((self.view().1 - 2.0 * MARGIN) / LINE).max(1.0) as usize;
        let before = self.caret_top();
        for _ in 0..lines {
            self.sel.apply(mv, extend, &self.doc, &mut self.layouts);
        }
        if let (Some(before), Some(after)) = (before, self.caret_top()) {
            self.scroll_by(after - before);
        }
        self.reveal();
    }

    /// The caret line's top in view DIPs, or `None` when it is more than a
    /// few screens away (walking further would lay out the whole chapter).
    fn caret_top(&mut self) -> Option<f32> {
        let far = 3.0 * self.view().1;
        let target = self.sel.caret.pos.para;
        let (mut i, mut y) = (self.scroll.para, MARGIN - self.scroll.offset);
        while i < target && y < far {
            y += self.tall(i) + GAP;
            i += 1;
        }
        while i > target && y > -far {
            i -= 1;
            y -= self.tall(i) + GAP;
        }
        (i == target)
            .then(|| y + self.head(i) + self.sel.caret.point(&self.doc, &mut self.layouts).1)
    }

    /// Scrolls just enough to keep the caret line inside the margins, or
    /// centres it after a long jump.
    fn reveal(&mut self) {
        let h = self.view().1;
        let delta = match self.caret_top() {
            None => {
                self.scroll = Scroll { para: self.sel.caret.pos.para, offset: 0.0 };
                let head = self.head(self.sel.caret.pos.para);
                MARGIN + head + self.sel.caret.point(&self.doc, &mut self.layouts).1 + LINE / 2.0
                    - h / 2.0
            }
            Some(top) if top < MARGIN => top - MARGIN,
            Some(top) if top + LINE > h - MARGIN => top + LINE - (h - MARGIN),
            Some(_) => 0.0,
        };
        // Stops a wheel animation; its timer ends on the next tick.
        self.pending = 0.0;
        self.scroll_by(delta);
        self.invalidate();
    }

    /// The caret nearest a point in view DIPs.
    fn hit(&mut self, (px, py): (f32, f32)) -> Caret {
        let x = self.column_x();
        let (mut i, mut y) = self.walk_back(py);
        while i + 1 < self.doc.paragraphs().len() && py >= y + self.tall(i) + GAP {
            y += self.tall(i) + GAP;
            i += 1;
        }
        let y = y + self.head(i);
        Caret::hit(&self.doc, &mut self.layouts, i, px - x, py - y)
    }

    /// Steps back from the scroll anchor to the first paragraph whose top is
    /// at or above `py` (view DIPs), or the first paragraph. Returns it and its top.
    fn walk_back(&mut self, py: f32) -> (usize, f32) {
        let (mut i, mut y) = (self.scroll.para, MARGIN - self.scroll.offset);
        while i > 0 && py < y {
            i -= 1;
            y -= self.tall(i) + GAP;
        }
        (i, y)
    }

    /// A mouse message's point in device pixels.
    fn pixel(lparam: LPARAM) -> (i32, i32) {
        (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32)
    }

    /// A mouse message's point in view DIPs.
    fn point(&self, lparam: LPARAM) -> (f32, f32) {
        let (x, y) = Self::pixel(lparam);
        (x as f32 * self.scale(), y as f32 * self.scale())
    }

    /// A left click; the second and third in quick succession select the word
    /// and the paragraph, and Shift+click extends the selection.
    fn press(&mut self, lparam: LPARAM) {
        let (x, y) = Self::pixel(lparam);
        let (n, t0, x0, y0) = self.clicks;
        let t = unsafe { GetMessageTime() };
        let near = unsafe {
            (x - x0).abs() <= GetSystemMetrics(SM_CXDOUBLECLK) / 2
                && (y - y0).abs() <= GetSystemMetrics(SM_CYDOUBLECLK) / 2
                && t.wrapping_sub(t0) as u32 <= GetDoubleClickTime()
        };
        let n = if near { n % 3 + 1 } else { 1 };
        self.clicks = (n, t, x, y);
        self.mouse = self.point(lparam);
        let to = self.hit(self.mouse);
        let unit = [Unit::Char, Unit::Word, Unit::Para][n - 1];
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let from = if shift && n == 1 {
            (self.sel.anchor, self.sel.anchor)
        } else {
            around(&self.doc, unit, to.pos)
        };
        self.drag = Some((unit, from));
        unsafe { SetCapture(self.hwnd) };
        self.drag_to();
    }

    fn drag_to(&mut self) {
        if let Some((unit, from)) = self.drag {
            let to = self.hit(self.mouse);
            self.sel.select(&self.doc, unit, from, to);
            self.invalidate();
        }
    }

    /// Inks the chapter's length while the mouse is over it.
    fn set_hover(&mut self, over: bool) {
        if over != self.hover {
            self.hover = over;
            self.invalidate();
        }
    }

    fn mouse_move(&mut self, lparam: LPARAM) {
        let (x, y) = self.point(lparam);
        let over = self.drag.is_none() && x < self.corner && y < NOTE.1 + LINE;
        if over && !self.hover {
            // Asks for WM_MOUSELEAVE, for when it goes straight to another monitor.
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            let _ = unsafe { TrackMouseEvent(&mut t) };
        }
        self.set_hover(over);
        if self.drag.is_some() {
            self.mouse = self.point(lparam);
            self.drag_to();
            if self.edge() != 0.0 {
                unsafe { SetTimer(Some(self.hwnd), DRAG_TIMER, 15, None) };
            }
        }
    }

    /// How fast a drag autoscrolls, in DIPs per tick: faster the further the
    /// pointer is into or past the top or bottom margin.
    fn edge(&self) -> f32 {
        let (y, h) = (self.mouse.1, self.view().1);
        (y.min(MARGIN) - MARGIN + (y - (h - MARGIN)).max(0.0)) / 3.0
    }

    fn autoscroll(&mut self) {
        let v = self.edge();
        if self.drag.is_none() || v == 0.0 {
            unsafe { _ = KillTimer(Some(self.hwnd), DRAG_TIMER) };
            return;
        }
        self.scroll_by(v);
        self.drag_to();
    }

    fn release(&mut self) {
        if self.drag.take().is_some() {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), DRAG_TIMER);
                // Sends WM_CAPTURECHANGED, which finds the app busy and is ignored.
                let _ = ReleaseCapture();
            }
        }
    }

    fn invalidate(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn paint(&mut self) -> Result<()> {
        unsafe {
            if self.rt.is_none() {
                let dpi = GetDpiForWindow(self.hwnd) as f32;
                let mut rc = RECT::default();
                GetClientRect(self.hwnd, &mut rc)?;
                let rt = self.d2d.CreateHwndRenderTarget(
                    &D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        dpiX: dpi,
                        dpiY: dpi,
                        ..Default::default()
                    },
                    &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                        hwnd: self.hwnd,
                        pixelSize: D2D_SIZE_U { width: rc.right as u32, height: rc.bottom as u32 },
                        presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                    },
                )?;
                let brush = rt.CreateSolidColorBrush(&rgb(0), None)?;
                let mark = rt.CreateSolidColorBrush(&rgb(0), None)?;
                self.rt = Some((rt, brush, mark));
            }
            let (rt, brush, mark) = self.rt.clone().unwrap();
            let paper = &PAPERS[self.paper];
            let ink = rgb(paper.ink);
            brush.SetColor(&ink);
            mark.SetColor(&rgb(paper.mark));
            let h = self.view().1;
            // Whole device pixels, so scrolled glyphs reuse their cached rasterisation.
            let px = 1.0 / self.scale();
            let snap = |v: f32| (v * px).round() / px;
            let x = self.column_x();
            let at = |y| Vector2 { x: snap(x), y: snap(y) };
            let fill = |[l, t, r, b]: [f32; 4], brush: &ID2D1SolidColorBrush| {
                let rc =
                    D2D_RECT_F { left: snap(l), top: snap(t), right: snap(r), bottom: snap(b) };
                rt.FillRectangle(&rc, brush);
            };
            // The caret on a line at `y`: from the ascent to the descent, two device pixels wide.
            let bar = |x, y| {
                let (left, top) = (snap(x), snap(y + LINE * 0.8 - FONT_SIZE * 0.95));
                fill([left, top, left + 2.0 / px, top + FONT_SIZE * 1.2], &brush);
            };
            // Include paragraphs reaching into the top margin.
            let (mut i, mut y) = self.walk_back(0.0);
            rt.BeginDraw();
            rt.Clear(Some(&rgb(paper.page)));
            let page = self.list.is_none() && !self.guide;
            if self.guide {
                let (title, th) = self.layouts.title("Keys")?;
                let lines = keys::GUIDE.map(keys::lines).into_iter().max().unwrap_or(0);
                // Higher than usual on a screen too short for the margins.
                let top = ((h - th - (lines + 1) as f32 * LINE) / 2.0).clamp(0.0, MARGIN);
                rt.DrawTextLayout(at(top), &title, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                let put = |text, italic, x, y, color| -> Result<()> {
                    let (l, _) = self.layouts.line(text, FONT_SIZE, italic)?;
                    brush.SetColor(color);
                    let origin = Vector2 { x: snap(x), y: snap(y) };
                    rt.DrawTextLayout(origin, &l, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                    Ok(())
                };
                let mut x = (self.view().0 / 2.0 - keys::COLUMN).max(0.0);
                for column in keys::GUIDE {
                    let mut y = top + th + LINE;
                    for (heading, rows) in column {
                        put(heading, true, x, y, &ink)?;
                        for (key, does) in *rows {
                            y += LINE;
                            put(key, false, x, y, &ink)?;
                            put(does, false, x + keys::KEYS, y, &rgb(paper.soft))?;
                        }
                        y += 2.0 * LINE;
                    }
                    x += keys::COLUMN;
                }
            } else if let Some(list) = &self.list {
                // The book's name, the filter with a caret, then a page of rows.
                let mut y = MARGIN;
                let (title, th) = self.layouts.title(&list.book_name())?;
                rt.DrawTextLayout(at(y), &title, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                y += th + LINE;
                let (query, qw) = self.layouts.line(&list.line(), FONT_SIZE, false)?;
                rt.DrawTextLayout(at(y), &query, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                if list.error.is_none() && !matches!(list.ask, Some(Ask::Delete(_))) {
                    bar(x + qw, y);
                }
                y += 2.0 * LINE;
                let rows = (((h - MARGIN - y) / LINE) as usize).max(1);
                for (k, e) in
                    list.shown().iter().enumerate().skip(list.index / rows * rows).take(rows)
                {
                    if k == list.index {
                        fill(
                            [x - LINE / 2.0, y, x + self.layouts.width() + LINE / 2.0, y + LINE],
                            &mark,
                        );
                    }
                    let (l, _) =
                        self.layouts.line(&e.label, FONT_SIZE, matches!(e.item, Item::Book(_)))?;
                    rt.DrawTextLayout(at(y), &l, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                    y += LINE;
                }
            }
            while page && i < self.doc.paragraphs().len() && y < h {
                if let Some((title, _)) = self.heading.as_ref().filter(|_| i == 0) {
                    rt.DrawTextLayout(at(y), title, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
                y += self.head(i);
                let (l, height) = self.layouts.get(&self.doc, i).clone();
                for [l, t, r, b] in highlight(&self.doc, &mut self.layouts, i, self.sel.range()) {
                    fill([x + l, y + t, x + r, y + b], &mark);
                }
                rt.DrawTextLayout(at(y), &l, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                if i == self.sel.caret.pos.para {
                    let (cx, cy) = self.sel.caret.point(&self.doc, &mut self.layouts);
                    bar(x + cx, y + cy);
                }
                y += height + GAP;
                i += 1;
            }
            // The chapter's length, when there is room for it beside the text.
            let n = count::characters(&self.doc);
            let note = |text: String| self.layouts.line(&text, NOTE_SIZE, true);
            let (rough, w) = note(count::rough(n))?;
            let right = NOTE.0 + w;
            let shown = page && n > 0 && right + LINE <= x;
            self.corner = if shown { right } else { 0.0 };
            if shown {
                let l = if self.hover { note(count::exact(n))?.0 } else { rough };
                brush.SetColor(&rgb(if self.hover { paper.ink } else { paper.faint }));
                let origin = Vector2 { x: snap(NOTE.0), y: snap(NOTE.1) };
                rt.DrawTextLayout(origin, &l, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
            match rt.EndDraw(None, None) {
                Err(e) if e.code() == D2DERR_RECREATE_TARGET => self.rt = None,
                r => r?,
            }
            let _ = ValidateRect(Some(self.hwnd), None);
        }
        Ok(())
    }
}

/// One of the IME's composition buffers, as raw bytes.
unsafe fn ime_bytes(himc: HIMC, kind: IME_COMPOSITION_STRING) -> Vec<u8> {
    unsafe {
        let n = ImmGetCompositionStringW(himc, kind, None, 0).max(0) as u32;
        let mut buf = vec![0u8; n as usize];
        let got = ImmGetCompositionStringW(himc, kind, Some(buf.as_mut_ptr() as _), n);
        buf.truncate(got.max(0) as usize);
        buf
    }
}

unsafe fn ime_text(himc: HIMC, kind: IME_COMPOSITION_STRING) -> String {
    let bytes = unsafe { ime_bytes(himc, kind) };
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&b| u16::from_le_bytes(b)).collect();
    String::from_utf16_lossy(&units)
}

/// Before input that could move or edit around an unfinished composition:
/// asks the IME to type it in, and drops it if the IME doesn't.
fn finish(hwnd: HWND) {
    if with_app(|a| a.ime.is_some()) == Some(true) {
        unsafe {
            let himc = ImmGetContext(hwnd);
            let _ = ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_COMPLETE, 0);
            let _ = ImmReleaseContext(hwnd, himc);
        }
        with_app(App::end_composition);
    }
}

/// Text as null-terminated UTF-16 bytes with CRLF line breaks, for CF_UNICODETEXT.
fn utf16(s: &str) -> Vec<u8> {
    s.replace('\n', "\r\n").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Replaces the clipboard's contents with `data`, one entry per format.
/// False when the clipboard is busy or any format failed.
fn put_clipboard(hwnd: HWND, data: &[(u32, Vec<u8>)]) -> bool {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let put = |format: u32, bytes: &[u8]| -> Result<()> {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            let p = GlobalLock(mem) as *mut u8;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                let _ = GlobalUnlock(mem);
            }
            // The clipboard owns the memory only once this succeeds.
            match SetClipboardData(format, Some(HANDLE(mem.0))) {
                Ok(_) if !p.is_null() => Ok(()),
                r => {
                    let _ = GlobalFree(Some(mem));
                    r.map(|_| ())
                }
            }
        };
        let ok = EmptyClipboard().is_ok() && data.iter().all(|(f, b)| put(*f, b).is_ok());
        let _ = CloseClipboard();
        ok
    }
}

/// The clipboard's text, if it holds any.
fn clipboard(hwnd: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(hwnd)).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h| {
            let mem = HGLOBAL(h.0);
            let p = GlobalLock(mem) as *const u16;
            if p.is_null() {
                return None;
            }
            let n = GlobalSize(mem) / 2;
            let units = std::slice::from_raw_parts(p, n);
            let len = units.iter().position(|&u| u == 0).unwrap_or(n);
            let s = String::from_utf16_lossy(&units[..len]);
            let _ = GlobalUnlock(mem);
            Some(s)
        });
        let _ = CloseClipboard();
        text
    }
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Runs `f` on the app, or returns `None` before it exists or on re-entry.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

/// The chapter named on the command line, its title and where it saves. A
/// file that exists but can't be read opens empty and is never saved over.
fn read(path: Option<PathBuf>) -> (String, Document, Option<PathBuf>) {
    // Absolute, so the list finds the book of a relative command-line path.
    let path = path.map(|p| std::path::absolute(&p).unwrap_or(p));
    let title = path.as_deref().map_or("Untitled".into(), title);
    let (text, path) = match path.as_ref().map(std::fs::read_to_string) {
        Some(Ok(text)) => (text, path),
        Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), path),
        _ => (String::new(), None),
    };
    (title, chapter::from_markdown(&text), path)
}

/// The title in a chapter's file name.
fn title(path: &Path) -> String {
    chapter::parse_path(path).map_or("Untitled", |c| c.1).to_owned()
}

/// `%APPDATA%\\Novelist`, where the app keeps everything.
fn appdata() -> PathBuf {
    std::env::var_os("APPDATA").map_or(PathBuf::new(), |a| PathBuf::from(a).join("Novelist"))
}

/// Where [`App::remember`] keeps the spot the app reopens on.
fn state_file() -> PathBuf {
    appdata().join("state.txt")
}

/// Where the page chosen with Ctrl+1 to 4 is kept. Not in `state.txt`, which
/// only exists once a chapter has been open.
fn paper_file() -> PathBuf {
    appdata().join("paper.txt")
}

/// Starts today's backup of `%APPDATA%\Novelist\library` on its own thread;
/// it is silent, and a failed or cut-off one is redone on the next launch.
fn backup() {
    let t = unsafe { GetLocalTime() };
    let today = format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
    std::thread::spawn(move || novelist::backup::daily(&appdata(), &today));
}

/// Covers the whole monitor the window is on, taskbar included.
fn fill(hwnd: HWND) {
    unsafe {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            let r = mi.rcMonitor;
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;

        let layouts = Layouts::new()?;
        let instance = GetModuleHandleW(None)?.into();
        let class = w!("Novelist");
        RegisterClassW(&WNDCLASSW {
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(wndproc),
            hCursor: LoadCursorW(None, IDC_IBEAM)?,
            // Icon 1 is assets/novelist.ico, embedded by build.rs.
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as _))?,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Novelist"),
            // No title bar or border: fill() makes it the whole screen.
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance),
            None,
        )?;
        backup();
        // The chapter on the command line, or else the one open last time if
        // it still exists; the caret and scroll come back when it is the same.
        let spot = std::fs::read_to_string(state_file()).ok().and_then(|s| Spot::parse(&s));
        let open = std::env::args_os().nth(1).map(PathBuf::from);
        let open = open.or_else(|| spot.as_ref().map(|s| s.path.clone()).filter(|p| p.exists()));
        let (title, doc, path) = read(open);
        let spot = spot.filter(|s| Some(&s.path) == path.as_ref()).map(|s| s.fit(&doc));
        let saved = chapter::to_markdown(&doc);
        let paper = paper::parse(&std::fs::read_to_string(paper_file()).unwrap_or_default());
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                d2d,
                rt: None,
                doc,
                layouts,
                scroll: spot.as_ref().map_or_else(Scroll::default, |s| s.scroll),
                sel: spot.map_or_else(Selection::default, |s| Selection::at(s.caret)),
                history: History::default(),
                drag: None,
                surrogate: 0,
                mouse: (0.0, 0.0),
                clicks: (0, 0, 0, 0),
                pending: 0.0,
                title,
                heading: None,
                ime: None,
                typing: None,
                path,
                saved,
                saver: Saver::default(),
                list: None,
                guide: false,
                paper,
                corner: 0.0,
                hover: false,
            })
        });
        // Sends WM_SIZE, which lays out the page.
        fill(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOWDEFAULT);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Dropping the saver waits for the last save to be written.
        APP.with(|a| a.borrow_mut().take());
    }
    Ok(())
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = match msg {
        WM_DESTROY => {
            with_app(|a| (a.save(), a.remember()));
            unsafe { PostQuitMessage(0) };
            Some(())
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => with_app(|a| a.paint().expect("paint")),
        WM_SIZE => with_app(App::resize),
        WM_MOUSEWHEEL => {
            let notches = (wparam.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
            with_app(|a| a.wheel(notches))
        }
        WM_TIMER if wparam.0 == DRAG_TIMER => with_app(App::autoscroll),
        // Not mid-composition: the timer fires again until it ends.
        WM_TIMER if wparam.0 == SAVE_TIMER => with_app(|a| _ = a.ime.is_none().then(|| a.save())),
        WM_TIMER => with_app(App::tick),
        WM_CHAR => with_app(|a| a.char(wparam.0 as u16)),
        WM_LBUTTONDOWN => {
            finish(hwnd);
            with_app(|a| _ = (a.list.is_none() && !a.guide).then(|| a.press(lparam)))
        }
        WM_MOUSEMOVE => with_app(|a| a.mouse_move(lparam)),
        WM_MOUSELEAVE => with_app(|a| a.set_hover(false)),
        WM_LBUTTONUP | WM_CAPTURECHANGED => with_app(App::release),
        WM_KILLFOCUS => {
            finish(hwnd);
            with_app(|a| (a.save(), a.remember()));
            Some(())
        }
        // The app draws the composition itself, not the IME's own window.
        WM_IME_SETCONTEXT => {
            let lparam = LPARAM(lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        WM_IME_STARTCOMPOSITION => Some(()),
        // Never passed on, or the result would arrive again as WM_CHARs.
        WM_IME_COMPOSITION => {
            with_app(|a| a.compose(lparam.0 as u32));
            Some(())
        }
        WM_IME_ENDCOMPOSITION => with_app(App::end_composition),
        // VK_PROCESSKEY is a key the IME took.
        WM_KEYDOWN if wparam.0 != VK_PROCESSKEY.0 as usize => {
            finish(hwnd);
            with_app(|a| a.key(VIRTUAL_KEY(wparam.0 as u16))).unwrap_or(false).then_some(())
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            // The render target is rebuilt at the new DPI on the next paint.
            with_app(App::resize);
            fill(hwnd);
            Some(())
        }
        _ => None,
    };
    match handled {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
