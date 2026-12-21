#![windows_subsystem = "windows"]

use std::cell::RefCell;

use novelist::document::{Document, Kind, Paragraph};
use novelist::scroll::{GAP, Scroll};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::{InvalidateRect, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};
use windows_numerics::Vector2;

/// Widest text column, in DIPs.
const COLUMN: f32 = 680.0;
const MARGIN: f32 = 60.0;
const FONT_SIZE: f32 = 20.0;
const LINE: f32 = FONT_SIZE * 1.5;
const PAPER: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.98,
    g: 0.97,
    b: 0.95,
    a: 1.0,
};
const INK: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.13,
    g: 0.13,
    b: 0.13,
    a: 1.0,
};
const SCROLL_TIMER: usize = 1;

/// One cached layout and its height per paragraph, dropped when the column width changes.
struct Layouts {
    dw: IDWriteFactory,
    format: IDWriteTextFormat,
    width: f32,
    cache: Vec<Option<(IDWriteTextLayout, f32)>>,
}

impl Layouts {
    fn get(&mut self, doc: &Document, i: usize) -> &(IDWriteTextLayout, f32) {
        self.cache.resize(doc.paragraphs().len(), None);
        let (dw, format, width) = (&self.dw, &self.format, self.width);
        self.cache[i].get_or_insert_with(|| {
            build(dw, format, width, &doc.paragraphs()[i]).expect("DirectWrite layout")
        })
    }
}

fn build(
    dw: &IDWriteFactory,
    format: &IDWriteTextFormat,
    width: f32,
    p: &Paragraph,
) -> Result<(IDWriteTextLayout, f32)> {
    let scene = p.kind() == Kind::SceneBreak;
    let text: Vec<u16> = if scene { "* * *" } else { p.text() }
        .encode_utf16()
        .collect();
    unsafe {
        let l = dw.CreateTextLayout(&text, format, width, f32::MAX)?;
        if scene {
            l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        }
        // Runs are in bytes; DirectWrite ranges are in UTF-16 units.
        let (mut at, mut start) = (0, 0);
        for r in p.runs() {
            let length = p.text()[at..at + r.len].encode_utf16().count() as u32;
            let range = DWRITE_TEXT_RANGE {
                startPosition: start,
                length,
            };
            if r.style.bold {
                l.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range)?;
            }
            if r.style.italic {
                l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, range)?;
            }
            at += r.len;
            start += length;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        l.GetMetrics(&mut m)?;
        Ok((l, m.height))
    }
}

struct App {
    hwnd: HWND,
    d2d: ID2D1Factory,
    rt: Option<(ID2D1HwndRenderTarget, ID2D1SolidColorBrush)>,
    doc: Document,
    layouts: Layouts,
    scroll: Scroll,
    /// Wheel distance not yet scrolled, in DIPs.
    pending: f32,
}

impl App {
    /// Client size in DIPs.
    fn view(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
            let scale = 96.0 / GetDpiForWindow(self.hwnd) as f32;
            (rc.right as f32 * scale, rc.bottom as f32 * scale)
        }
    }

    /// Moves `delta` DIPs and returns how far it really moved.
    fn scroll_by(&mut self, delta: f32) -> f32 {
        let view = self.view().1;
        let (doc, layouts) = (&self.doc, &mut self.layouts);
        let n = doc.paragraphs().len();
        self.scroll
            .scroll_by(delta, view, n, |i| layouts.get(doc, i).1)
    }

    fn resize(&mut self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
            if let Some((rt, _)) = &self.rt {
                let size = D2D_SIZE_U {
                    width: rc.right as u32,
                    height: rc.bottom as u32,
                };
                rt.Resize(&size).expect("resize render target");
            }
        }
        let width = (self.view().0 - 2.0 * MARGIN).clamp(100.0, COLUMN);
        if width != self.layouts.width {
            self.layouts.width = width;
            self.layouts.cache.clear();
        }
        self.scroll_by(0.0);
        self.invalidate();
    }

    fn wheel(&mut self, notches: f32) {
        let mut lines = 3u32;
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                Some(&mut lines as *mut u32 as _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        let step = if lines == u32::MAX {
            // WHEEL_PAGESCROLL: one screen per notch.
            self.view().1 - 2.0 * MARGIN
        } else {
            lines as f32 * LINE
        };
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
        let step = if self.pending.abs() < 1.0 {
            self.pending
        } else {
            self.pending * 0.35
        };
        let moved = self.scroll_by(step);
        self.pending = if moved == step {
            self.pending - step
        } else {
            0.0
        };
        if self.pending == 0.0 {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), SCROLL_TIMER);
            }
        }
        self.invalidate();
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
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
                        pixelSize: D2D_SIZE_U {
                            width: rc.right as u32,
                            height: rc.bottom as u32,
                        },
                        presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                    },
                )?;
                let brush = rt.CreateSolidColorBrush(&INK, None)?;
                self.rt = Some((rt, brush));
            }
            let (rt, brush) = self.rt.clone().unwrap();
            let (w, h) = self.view();
            // Whole device pixels, so scrolled glyphs reuse their cached rasterisation.
            let px = GetDpiForWindow(self.hwnd) as f32 / 96.0;
            let snap = |v: f32| (v * px).round() / px;
            let x = ((w - self.layouts.width) / 2.0).max(0.0);
            // Start at the anchor, then step back over paragraphs reaching into the top margin.
            let mut i = self.scroll.para;
            let mut y = MARGIN - self.scroll.offset;
            while i > 0 && y > 0.0 {
                i -= 1;
                y -= self.layouts.get(&self.doc, i).1 + GAP;
            }
            rt.BeginDraw();
            rt.Clear(Some(&PAPER));
            while i < self.doc.paragraphs().len() && y < h {
                let (l, height) = self.layouts.get(&self.doc, i);
                rt.DrawTextLayout(
                    Vector2 {
                        x: snap(x),
                        y: snap(y),
                    },
                    l,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                y += height + GAP;
                i += 1;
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

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Runs `f` on the app, or returns `None` before it exists or on re-entry.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

// ponytail: plain-text loader (paragraphs split by blank lines) to try the renderer; #16 replaces it.
fn load() -> Document {
    let text = std::env::args_os()
        .nth(1)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .replace("\r\n", "\n");
    Document::from_paragraphs(text.split("\n\n").map(Paragraph::new).collect())
}

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let format = dw.CreateTextFormat(
            w!("Georgia"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            FONT_SIZE,
            w!("en-us"),
        )?;
        // Uniform, so a fallback font (say for 漢字) can't make one line taller.
        format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, LINE, LINE * 0.8)?;

        let instance = GetModuleHandleW(None)?.into();
        let class = w!("Novelist");
        RegisterClassW(&WNDCLASSW {
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(wndproc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Novelist"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance),
            None,
        )?;
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                d2d,
                rt: None,
                doc: load(),
                layouts: Layouts {
                    dw,
                    format,
                    width: 0.0,
                    cache: Vec::new(),
                },
                scroll: Scroll::default(),
                pending: 0.0,
            })
        });
        with_app(App::resize);
        let _ = ShowWindow(hwnd, SW_SHOWDEFAULT);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = match msg {
        WM_DESTROY => {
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
        WM_TIMER => with_app(App::tick),
        WM_DPICHANGED => {
            // The render target is rebuilt at the new DPI on the next paint.
            with_app(|a| a.rt = None);
            let r = unsafe { &*(lparam.0 as *const RECT) };
            unsafe {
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
            Some(())
        }
        _ => None,
    };
    match handled {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
