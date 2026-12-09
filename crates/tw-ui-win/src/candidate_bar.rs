use std::cell::RefCell;
use std::rc::Rc;

use tw_core::{CandidatesView, Language};

use crate::bar_paint::{paint_bar, BarMode, BarState};
use crate::ffi::{
    clear_bar_handler, create_popup_window, destroy_window, hide_window, install_bar_handler,
    invalidate_rect, post_message, register_bar_class, set_layered_alpha, set_window_pos,
    show_no_activate, track_mouse_leave, Hwnd, Rect, MA_NOACTIVATE, WM_APP, WM_ERASEBKGND,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSELEAVE, WM_MOUSEMOVE, WM_PAINT,
};
use crate::placement::place_bar;

pub const BAR_CLASS: &str = "TranslatorWriterBar";
pub const WM_BAR_COMMIT: u32 = WM_APP + 1;
pub const WM_BAR_DISMISS: u32 = WM_APP + 2;

const MAX_VISIBLE_ITEMS: usize = 6;
const STALE_ALPHA: u8 = 140;
const FRESH_ALPHA: u8 = 255;

pub struct CandidateBar {
    owner: Hwnd,
    hwnd: Option<Hwnd>,
    class_registered: bool,
    visible: bool,
    shared: Rc<RefCell<BarState>>,
}

impl CandidateBar {
    pub fn new(owner: Hwnd, dpi: u32, font_pt: u32) -> Self {
        Self {
            owner,
            hwnd: None,
            class_registered: false,
            visible: false,
            shared: Rc::new(RefCell::new(BarState::new(owner, dpi, font_pt))),
        }
    }

    pub fn set_dpi(&mut self, dpi: u32, font_pt: u32) {
        let mut st = self.shared.borrow_mut();
        st.dpi = dpi;
        st.font_pt = font_pt;
        st.fonts = None;
    }

    pub fn show(
        &mut self,
        view: &CandidatesView,
        target: Language,
        caret_screen: Rect,
        work: Rect,
    ) {
        let visible_items: Vec<String> = view
            .items
            .iter()
            .take(MAX_VISIBLE_ITEMS)
            .map(|c| c.text.clone())
            .collect();
        let overflow = view.items.len().saturating_sub(MAX_VISIBLE_ITEMS);
        {
            let mut st = self.shared.borrow_mut();
            st.target = target;
            st.hover = None;
            st.mode = Some(BarMode::Candidates {
                items: visible_items,
                highlight: view.highlight,
                overflow,
            });
        }
        let alpha = if view.stale { STALE_ALPHA } else { FRESH_ALPHA };
        self.present(caret_screen, work, alpha);
    }

    pub fn show_error(&mut self, msg: &str, target: Language, caret_screen: Rect, work: Rect) {
        {
            let mut st = self.shared.borrow_mut();
            st.target = target;
            st.hover = None;
            st.mode = Some(BarMode::Error(msg.to_string()));
        }
        self.present(caret_screen, work, FRESH_ALPHA);
    }

    pub fn hide(&mut self) {
        if let Some(hwnd) = self.hwnd {
            if self.visible {
                hide_window(hwnd);
                self.visible = false;
            }
        }
        let mut st = self.shared.borrow_mut();
        st.hover = None;
    }

    fn ensure_window(&mut self) -> Option<Hwnd> {
        if let Some(hwnd) = self.hwnd {
            return Some(hwnd);
        }
        if !self.class_registered {
            if register_bar_class(BAR_CLASS).is_err() {
                return None;
            }
            self.class_registered = true;
        }
        let handler_state = Rc::clone(&self.shared);
        install_bar_handler(Box::new(move |hwnd, msg, w_param, l_param| {
            dispatch_bar_message(&handler_state, hwnd, msg, w_param, l_param)
        }));
        let Ok(hwnd) = create_popup_window(BAR_CLASS, self.owner) else {
            clear_bar_handler();
            return None;
        };
        self.hwnd = Some(hwnd);
        Some(hwnd)
    }

    fn present(&mut self, caret_screen: Rect, work: Rect, alpha: u8) {
        let Some(hwnd) = self.ensure_window() else {
            return;
        };
        let (dpi, w, h) = {
            let mut st = self.shared.borrow_mut();
            let (w, h) = st.rebuild_layout(work);
            (st.dpi, w, h)
        };
        let (x, y) = place_bar(caret_screen, work, dpi, w, h);
        set_layered_alpha(hwnd, alpha);
        set_window_pos(hwnd, x, y, w, h, false);
        show_no_activate(hwnd);
        self.visible = true;
        invalidate_rect(hwnd, None);
    }
}

impl Drop for CandidateBar {
    fn drop(&mut self) {
        if let Some(hwnd) = self.hwnd.take() {
            destroy_window(hwnd);
            clear_bar_handler();
        }
    }
}

fn dispatch_bar_message(
    shared: &Rc<RefCell<BarState>>,
    hwnd: Hwnd,
    msg: u32,
    _w_param: usize,
    l_param: isize,
) -> Option<isize> {
    match msg {
        WM_ERASEBKGND => Some(1),
        WM_MOUSEACTIVATE => Some(MA_NOACTIVATE),
        WM_MOUSEMOVE => {
            track_mouse_leave(hwnd);
            let (mx, my) = unpack_coords(l_param);
            let mut st = shared.borrow_mut();
            let next_hover = st.hit_test_item(mx, my);
            if st.hover != next_hover {
                st.hover = next_hover;
                invalidate_rect(hwnd, None);
            }
            Some(0)
        }
        WM_MOUSELEAVE => {
            let mut st = shared.borrow_mut();
            if st.hover.take().is_some() {
                invalidate_rect(hwnd, None);
            }
            Some(0)
        }
        WM_LBUTTONUP => {
            let (mx, my) = unpack_coords(l_param);
            let st = shared.borrow();
            match st.hit_test_item(mx, my) {
                Some(idx) => {
                    post_message(st.owner, WM_BAR_COMMIT, idx, 0);
                }
                None => {
                    post_message(st.owner, WM_BAR_DISMISS, 0, 0);
                }
            }
            Some(0)
        }
        WM_PAINT => {
            let mut st = shared.borrow_mut();
            paint_bar(hwnd, &mut st);
            Some(0)
        }
        _ => None,
    }
}

fn unpack_coords(l_param: isize) -> (i32, i32) {
    let x = ((l_param & 0xFFFF) as u16) as i16 as i32;
    let y = (((l_param >> 16) & 0xFFFF) as u16) as i16 as i32;
    (x, y)
}
