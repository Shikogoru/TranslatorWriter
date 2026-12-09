use tw_core::{Document, Range};

use crate::ffi::{
    begin_paint, client_rect, create_memory_dc, draw_solid_rect, draw_text, fill_rect, rgb, Hwnd,
    MemoryDc, Rect,
};
use crate::font::{FontRole, FontSet};
use crate::text_layout::{caret_point, Layout};

pub const PADDING_X: i32 = 8;
pub const PADDING_Y: i32 = 8;
pub const CARET_TIMER_ID: usize = 1;
pub const CARET_BLINK_MS: u32 = 530;

pub fn caret_width(dpi: u32) -> i32 {
    if dpi >= 144 {
        2
    } else {
        1
    }
}

pub fn clamp_scroll(layout: &Layout, client_w: i32, client_h: i32, sx: &mut i32, sy: &mut i32) {
    let max_x = (layout.max_width + PADDING_X * 2 - client_w).max(0);
    let max_y = (layout.total_height + PADDING_Y * 2 - client_h).max(0);
    *sx = (*sx).clamp(0, max_x);
    *sy = (*sy).clamp(0, max_y);
}

pub fn ensure_caret_visible(
    layout: &Layout,
    caret: usize,
    client_w: i32,
    client_h: i32,
    dpi: u32,
    sx: &mut i32,
    sy: &mut i32,
) {
    let (cx, cy, ch) = caret_point(layout, caret);
    let doc_x = PADDING_X + cx;
    let doc_y = PADDING_Y + cy;
    let cw = caret_width(dpi);

    if doc_x < *sx + PADDING_X {
        *sx = (doc_x - PADDING_X).max(0);
    } else if doc_x + cw > *sx + client_w - PADDING_X {
        *sx = (doc_x + cw - client_w + PADDING_X).max(0);
    }

    if doc_y < *sy + PADDING_Y {
        *sy = (doc_y - PADDING_Y).max(0);
    } else if doc_y + ch > *sy + client_h - PADDING_Y {
        *sy = (doc_y + ch - client_h + PADDING_Y).max(0);
    }
    clamp_scroll(layout, client_w, client_h, sx, sy);
}

pub fn caret_client_rect(layout: &Layout, caret: usize, dpi: u32, sx: i32, sy: i32) -> Rect {
    let (cx, cy, ch) = caret_point(layout, caret);
    let left = PADDING_X + cx - sx;
    let top = PADDING_Y + cy - sy;
    Rect {
        left,
        top,
        right: left + caret_width(dpi),
        bottom: top + ch,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint(
    hwnd: Hwnd,
    doc: &Document,
    layout: &Layout,
    fonts: &FontSet,
    tab_width: i32,
    scroll_x: i32,
    scroll_y: i32,
    caret_visible: bool,
) {
    let rc = client_rect(hwnd);
    let client_w = (rc.right - rc.left).max(1);
    let client_h = (rc.bottom - rc.top).max(1);
    let Ok(paint_dc) = begin_paint(hwnd) else {
        return;
    };
    let Ok(mem) = create_memory_dc(&paint_dc, client_w, client_h) else {
        return;
    };

    fill_rect(&mem, rc, rgb(255, 255, 255));
    let text = doc.text();
    let sel = doc.selection();
    let preedit = doc.preedit();
    let tab_dc = if text.contains('\t') {
        crate::ffi::screen_dc().ok()
    } else {
        None
    };

    for line in &layout.lines {
        let line_top = PADDING_Y + line.top - scroll_y;
        let line_bottom = line_top + line.height();
        if line_bottom < 0 || line_top > client_h {
            continue;
        }

        if let Some(s) = sel {
            draw_selection_for_line(&mem, line, s, scroll_x, line_top, line_bottom);
        }

        for run in &line.runs {
            let run_slice = text.get(run.start..run.end).unwrap_or("");
            if let Some(font) = fonts.handle(run.role) {
                let run_metrics = fonts.metrics(run.role);
                let draw_y = PADDING_Y + line.baseline - scroll_y - run_metrics.ascent;
                draw_run_text(
                    &mem,
                    font,
                    tab_dc.as_ref(),
                    fonts,
                    run.role,
                    PADDING_X + run.x - scroll_x,
                    draw_y,
                    run_slice,
                    tab_width,
                );
            }
        }

        if let Some(pre) = preedit {
            draw_preedit_for_line(
                &mem,
                line,
                pre,
                scroll_x,
                PADDING_Y + line.baseline - scroll_y,
            );
        }
    }

    if caret_visible {
        let caret_rc = caret_client_rect(layout, doc.caret(), fonts.dpi(), scroll_x, scroll_y);
        draw_solid_rect(&mem, caret_rc, rgb(0, 0, 0));
    }

    mem.blit_to(&paint_dc);
}

fn draw_selection_for_line(
    mem: &MemoryDc,
    line: &crate::text_layout::LayoutLine,
    sel: Range,
    scroll_x: i32,
    line_top: i32,
    line_bottom: i32,
) {
    let ov_start = sel.start.max(line.start);
    let ov_end = sel.end.min(line.end);
    if ov_start >= ov_end {
        return;
    }
    let sel_color = rgb(204, 228, 255);
    for run in &line.runs {
        let r_start = ov_start.max(run.start);
        let r_end = ov_end.min(run.end);
        if r_start >= r_end {
            continue;
        }
        let x0 = PADDING_X + line.x_at(r_start) - scroll_x;
        let x1 = PADDING_X + line.x_at(r_end) - scroll_x;
        if x1 > x0 {
            draw_solid_rect(
                mem,
                Rect {
                    left: x0,
                    top: line_top,
                    right: x1,
                    bottom: line_bottom,
                },
                sel_color,
            );
        }
    }
}

fn draw_preedit_for_line(
    mem: &MemoryDc,
    line: &crate::text_layout::LayoutLine,
    pre: Range,
    scroll_x: i32,
    baseline_y: i32,
) {
    let ov_start = pre.start.max(line.start);
    let ov_end = pre.end.min(line.end);
    if ov_start >= ov_end {
        return;
    }
    let x0 = PADDING_X + line.x_at(ov_start) - scroll_x;
    let x1 = PADDING_X + line.x_at(ov_end) - scroll_x;
    let dot_color = rgb(102, 102, 102);
    let dot_y = baseline_y + 1;
    let mut x = x0;
    while x < x1 {
        fill_rect(
            mem,
            Rect {
                left: x,
                top: dot_y,
                right: x + 1,
                bottom: dot_y + 1,
            },
            dot_color,
        );
        x += 2;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_run_text(
    mem: &MemoryDc,
    font: &crate::ffi::FontHandle,
    dc: Option<&crate::ffi::ScreenDc>,
    fonts: &FontSet,
    role: FontRole,
    start_x: i32,
    y: i32,
    slice: &str,
    tab_width: i32,
) {
    let black = rgb(0, 0, 0);
    if !slice.contains('\t') {
        draw_text(mem, font, start_x, y, slice, black);
        return;
    }
    let mut x = start_x;
    for (idx, part) in slice.split('\t').enumerate() {
        if idx > 0 {
            x += tab_width;
        }
        if !part.is_empty() {
            draw_text(mem, font, x, y, part, black);
            if let (Some(screen), Some(h)) = (dc, fonts.handle(role)) {
                x += crate::ffi::text_width(screen, h, part);
            }
        }
    }
}
