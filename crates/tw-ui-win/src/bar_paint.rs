use tw_core::{runs_of, CjkContext, Language};

use crate::bar_metrics::{bar_height, max_lines, max_width};
use crate::ffi::{
    begin_paint, client_rect, create_memory_dc, draw_text, fill_rect, rgb, screen_dc, text_width,
    Hwnd, MemoryDc, Rect, ScreenDc,
};
use crate::font::{mul_div, role_for, FontRole, FontSet};

const SINGLE_LINE_HEIGHT_96: u32 = 26;
const ITEM_PAD_X_96: u32 = 8;
const MAX_BAR_LINES: usize = 3;

#[derive(Clone)]
pub(crate) enum BarMode {
    Candidates {
        items: Vec<String>,
        highlight: usize,
        overflow: usize,
    },
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChipKind {
    Candidate(usize),
    Badge,
    Error,
}

#[derive(Clone)]
pub(crate) struct ChipLayout {
    pub left: i32,
    pub right: i32,
    pub lines: Vec<String>,
    pub kind: ChipKind,
}

pub(crate) struct BarState {
    pub owner: Hwnd,
    pub dpi: u32,
    pub font_pt: u32,
    pub fonts: Option<FontSet>,
    pub target: Language,
    pub mode: Option<BarMode>,
    pub chips: Vec<ChipLayout>,
    pub hover: Option<usize>,
    pub width: i32,
    pub height: i32,
}

impl BarState {
    pub fn new(owner: Hwnd, dpi: u32, font_pt: u32) -> Self {
        Self {
            owner,
            dpi,
            font_pt,
            fonts: None,
            target: Language::Zh,
            mode: None,
            chips: Vec::new(),
            hover: None,
            width: 0,
            height: 0,
        }
    }

    pub fn bar_pt(&self) -> u32 {
        self.font_pt.clamp(8, 24)
    }

    pub fn ensure_fonts(&mut self) -> Result<&mut FontSet, u32> {
        if self.fonts.is_none() {
            let set = FontSet::new(self.dpi, self.bar_pt())?;
            self.fonts = Some(set);
        }
        self.fonts.as_mut().ok_or(0)
    }

    pub fn cjk_ctx(&self) -> CjkContext {
        cjk_context_for_lang(self.target)
    }

    fn line_metrics(&self, ctx: CjkContext) -> (i32, i32, i32) {
        let (asc, desc) = if let Some(fonts) = self.fonts.as_ref() {
            let m_lat = fonts.metrics(FontRole::Latin);
            let m_cjk = fonts.metrics(role_for(tw_core::ScriptClass::Han, ctx));
            (
                m_lat.ascent.max(m_cjk.ascent),
                m_lat.descent.max(m_cjk.descent),
            )
        } else {
            (12, 3)
        };
        let line_h = (asc + desc + 2).max(16);
        (asc, desc, line_h)
    }

    pub fn rebuild_layout(&mut self, work: Rect) -> (i32, i32) {
        let dpi = self.dpi.max(1);
        let work_w = (work.right - work.left).max(0);
        let work_h = (work.bottom - work.top).max(0);
        let pad_x = mul_div(ITEM_PAD_X_96, dpi, 96);
        let single_h = mul_div(SINGLE_LINE_HEIGHT_96, dpi, 96).max(18);
        let max_w = max_width(work_w, dpi);
        let ctx = self.cjk_ctx();
        let target = self.target;
        let mode = self.mode.clone();

        let Ok(dc) = screen_dc() else {
            return self.empty_layout(max_w, single_h);
        };
        if self.ensure_fonts().is_err() {
            return self.empty_layout(max_w, single_h);
        }

        let (_, _, line_h) = self.line_metrics(ctx);
        let line_cap = if work_h > 0 {
            max_lines(work_h, line_h)
        } else {
            MAX_BAR_LINES
        };
        let mut used_lines = 1usize;
        let mut chips = Vec::new();
        let mut x = 1; // Chừa 1px viền trái.

        let badge = target_badge(target).to_string();
        if let Some(fonts) = self.fonts.as_mut() {
            fonts.ensure_roles_for_text(&dc, &badge, ctx);
        }
        let badge_w = self
            .fonts
            .as_ref()
            .map_or(24, |f| measure_chip_text(&dc, f, &badge, ctx));
        x = push_chip(
            &mut chips,
            x,
            x + pad_x * 2 + badge_w,
            vec![badge],
            ChipKind::Badge,
        );

        match mode {
            Some(BarMode::Error(msg)) => {
                let raw = format!("⚠ {msg}");
                let max_text_w = (max_w - 1 - (x + 1) - pad_x * 2).max(12);
                let lines = wrap_with_fonts(&dc, &mut self.fonts, &raw, max_text_w, line_cap, ctx);
                used_lines = used_lines.max(lines.len());
                let tw = max_line_w(&dc, self.fonts.as_ref(), &lines, ctx).max(40);
                let r = (x + 1 + pad_x * 2 + tw).min(max_w - 1);
                x = push_chip(&mut chips, x + 1, r, lines, ChipKind::Error);
            }
            Some(BarMode::Candidates {
                items, overflow, ..
            }) => {
                let mut total_hidden = overflow;
                let base_ov_w = if overflow > 0 {
                    measure_badge_slot(&dc, &mut self.fonts, &format!("+{overflow}"), pad_x, ctx)
                } else {
                    0
                };
                let ell_w = self.fonts.as_mut().map_or(10, |f| {
                    f.ensure_roles_for_text(&dc, "…", ctx);
                    measure_chip_text(&dc, f, "…", ctx)
                });

                for (idx, item) in items.iter().enumerate() {
                    if let Some(fonts) = self.fonts.as_mut() {
                        fonts.ensure_roles_for_text(&dc, item, ctx);
                    }
                    let tw = fonts_ref_w(&dc, self.fonts.as_ref(), item, ctx);
                    let divider_w = 1;
                    let rem_after = items.len() - idx - 1;
                    let ov_slot = if total_hidden + rem_after > 0 {
                        let n = if idx == 0 && rem_after > 0 {
                            overflow + rem_after
                        } else {
                            overflow
                        };
                        if n == overflow && base_ov_w > 0 {
                            base_ov_w
                        } else {
                            measure_badge_slot(&dc, &mut self.fonts, &format!("+{n}"), pad_x, ctx)
                        }
                    } else {
                        0
                    };
                    let slot_guard = if idx == 0 { base_ov_w } else { ov_slot };
                    let avail_chip = max_w - 1 - (x + divider_w) - slot_guard;
                    let avail_text = (avail_chip - pad_x * 2).max(0);
                    if tw <= avail_text {
                        let r = x + divider_w + pad_x * 2 + tw;
                        let item_lines = vec![item.clone()];
                        x = push_chip(
                            &mut chips,
                            x + divider_w,
                            r,
                            item_lines,
                            ChipKind::Candidate(idx),
                        );
                    } else if idx == 0 || avail_text >= ell_w * 2 {
                        let lines = wrap_with_fonts(
                            &dc,
                            &mut self.fonts,
                            item,
                            avail_text.max(ell_w),
                            line_cap,
                            ctx,
                        );
                        used_lines = used_lines.max(lines.len());
                        let mw = max_line_w(&dc, self.fonts.as_ref(), &lines, ctx);
                        let r = (x + divider_w + pad_x * 2 + mw).min(max_w - 1 - slot_guard);
                        x = push_chip(
                            &mut chips,
                            x + divider_w,
                            r,
                            lines,
                            ChipKind::Candidate(idx),
                        );
                    } else {
                        total_hidden += items.len() - idx;
                        break;
                    }
                }

                if total_hidden > 0 {
                    let ov_text = format!("+{total_hidden}");
                    let ov_w = measure_badge_slot(&dc, &mut self.fonts, &ov_text, pad_x, ctx);
                    if x + ov_w < max_w {
                        x = push_chip(&mut chips, x + 1, x + ov_w, vec![ov_text], ChipKind::Badge);
                    }
                }
            }
            None => {}
        }

        self.chips = chips;
        self.width = (x + 1).clamp(40, max_w);
        self.height = bar_height(work_h, used_lines, line_h, single_h, dpi);
        (self.width, self.height)
    }

    fn empty_layout(&mut self, max_w: i32, single_h: i32) -> (i32, i32) {
        self.chips.clear();
        self.width = max_w.min(120);
        self.height = single_h;
        (self.width, self.height)
    }

    pub fn hit_test_item(&self, mx: i32, my: i32) -> Option<usize> {
        if my < 0 || my >= self.height {
            return None;
        }
        self.chips
            .iter()
            .find(|chip| mx >= chip.left && mx < chip.right)
            .and_then(|chip| match chip.kind {
                ChipKind::Candidate(i) => Some(i),
                _ => None,
            })
    }
}

pub(crate) fn paint_bar(hwnd: Hwnd, st: &mut BarState) {
    let rc = client_rect(hwnd);
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);
    let Ok(paint_dc) = begin_paint(hwnd) else {
        return;
    };
    let Ok(mem) = create_memory_dc(&paint_dc, w, h) else {
        return;
    };

    let bg = rgb(0xF7, 0xF7, 0xF7);
    let border = rgb(0x9A, 0x9A, 0x9A);
    let divider = rgb(0xD0, 0xD0, 0xD0);
    let highlight_bg = rgb(0x3A, 0x6E, 0xA5);
    let hover_bg = rgb(0xE6, 0xEE, 0xF7);
    let fg_normal = rgb(0x1E, 0x1E, 0x1E);
    let fg_highlight = rgb(0xFF, 0xFF, 0xFF);
    let fg_muted = rgb(0x5A, 0x5A, 0x5A);
    let fg_error = rgb(0x8A, 0x1F, 0x11);

    fill_rect(&mem, rc, bg);

    let highlight_idx = match &st.mode {
        Some(BarMode::Candidates { highlight, .. }) => Some(*highlight),
        _ => None,
    };
    let hover_idx = st.hover;
    let ctx = st.cjk_ctx();
    let pad_x = mul_div(ITEM_PAD_X_96, st.dpi.max(1), 96);
    let dc = screen_dc().ok();
    let (line_ascent, line_descent, line_h) = st.line_metrics(ctx);

    for (pos, chip) in st.chips.iter().enumerate() {
        if pos > 0 {
            fill_rect(
                &mem,
                Rect {
                    left: chip.left - 1,
                    top: 1,
                    right: chip.left,
                    bottom: h - 1,
                },
                divider,
            );
        }

        let idx = match chip.kind {
            ChipKind::Candidate(i) => Some(i),
            _ => None,
        };
        let is_selected = idx.is_some() && idx == highlight_idx;
        let is_hovered = !is_selected && idx.is_some() && idx == hover_idx;
        if is_selected || is_hovered {
            fill_rect(
                &mem,
                Rect {
                    left: chip.left,
                    top: 1,
                    right: chip.right,
                    bottom: h - 1,
                },
                if is_selected { highlight_bg } else { hover_bg },
            );
        }

        let fg = if is_selected {
            fg_highlight
        } else {
            match chip.kind {
                ChipKind::Error => fg_error,
                ChipKind::Badge => fg_muted,
                ChipKind::Candidate(_) => fg_normal,
            }
        };

        if let Some(fonts) = st.fonts.as_ref() {
            let line_count = chip.lines.len().max(1) as i32;
            let start_top = if line_count == 1 {
                ((h - (line_ascent + line_descent)) / 2).max(1)
            } else {
                ((h - line_count * line_h) / 2).max(2)
            };
            for (li, line) in chip.lines.iter().enumerate() {
                let baseline_y = start_top + (li as i32) * line_h + line_ascent;
                draw_chip_text(
                    &mem,
                    dc.as_ref(),
                    fonts,
                    chip.left + pad_x,
                    baseline_y,
                    line,
                    ctx,
                    fg,
                );
            }
        }
    }

    for (l, t, r, b) in [
        (0, 0, w, 1),
        (0, h - 1, w, h),
        (0, 0, 1, h),
        (w - 1, 0, w, h),
    ] {
        fill_rect(
            &mem,
            Rect {
                left: l,
                top: t,
                right: r,
                bottom: b,
            },
            border,
        );
    }

    mem.blit_to(&paint_dc);
}

pub fn wrap_words(text: &str, max_chars: usize) -> Vec<String> {
    wrap_text_measured(text, max_chars.max(1) as i32, MAX_BAR_LINES, |s| {
        s.chars().count() as i32
    })
}

pub fn wrap_cjk(text: &str, max_chars: usize) -> Vec<String> {
    wrap_words(text, max_chars)
}

fn wrap_with_fonts(
    dc: &ScreenDc,
    fonts_opt: &mut Option<FontSet>,
    text: &str,
    max_w: i32,
    line_cap: usize,
    ctx: CjkContext,
) -> Vec<String> {
    let Some(fonts) = fonts_opt.as_mut() else {
        return vec![text.to_string()];
    };
    fonts.ensure_roles_for_text(dc, text, ctx);
    fonts.ensure_roles_for_text(dc, "…", ctx);
    wrap_text_measured(text, max_w, line_cap, |s| {
        measure_chip_text(dc, fonts, s, ctx)
    })
}

fn wrap_text_measured<F>(text: &str, max_w: i32, max_lines: usize, mut measure: F) -> Vec<String>
where
    F: FnMut(&str) -> i32,
{
    let cap_lines = max_lines.max(1);
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return vec![String::new()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();

    for tok in tokens {
        let candidate = if current.is_empty() {
            tok.to_string()
        } else {
            format!("{current} {tok}")
        };
        if measure(&candidate) <= max_w {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if measure(tok) <= max_w {
            current = tok.to_string();
        } else {
            let mut rest = tok;
            while !rest.is_empty() {
                let split_at = fit_prefix_bytes(rest, max_w, &mut measure, true);
                let (head, tail) = rest.split_at(split_at);
                if tail.is_empty() {
                    current = head.to_string();
                } else {
                    lines.push(head.to_string());
                }
                rest = tail;
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.len() <= cap_lines {
        return lines;
    }

    lines.truncate(cap_lines);
    let ell_w = measure("…");
    if let Some(last) = lines.last_mut() {
        let cut = fit_prefix_bytes(last, (max_w - ell_w).max(0), &mut measure, false);
        let prefix = last.get(..cut).unwrap_or("").trim_end();
        *last = if prefix.is_empty() {
            "…".to_string()
        } else {
            format!("{prefix}…")
        };
    }
    lines
}

fn fit_prefix_bytes<F>(text: &str, max_w: i32, measure: &mut F, at_least_one: bool) -> usize
where
    F: FnMut(&str) -> i32,
{
    let mut bounds: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    bounds.push(text.len());
    let mut lo = usize::from(at_least_one && bounds.len() > 1);
    let mut hi = bounds.len().saturating_sub(1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let end = bounds.get(mid).copied().unwrap_or(0);
        let slice = text.get(..end).unwrap_or("");
        if measure(slice) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    bounds.get(lo).copied().unwrap_or(0)
}

fn push_chip(
    chips: &mut Vec<ChipLayout>,
    left: i32,
    right: i32,
    lines: Vec<String>,
    kind: ChipKind,
) -> i32 {
    chips.push(ChipLayout {
        left,
        right,
        lines,
        kind,
    });
    right
}

fn fonts_ref_w(dc: &ScreenDc, fonts: Option<&FontSet>, text: &str, ctx: CjkContext) -> i32 {
    fonts.map_or(40, |f| measure_chip_text(dc, f, text, ctx))
}

fn max_line_w(dc: &ScreenDc, fonts: Option<&FontSet>, lines: &[String], ctx: CjkContext) -> i32 {
    lines
        .iter()
        .map(|l| fonts_ref_w(dc, fonts, l, ctx))
        .max()
        .unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn draw_chip_text(
    mem: &MemoryDc,
    dc: Option<&ScreenDc>,
    fonts: &FontSet,
    start_x: i32,
    baseline_y: i32,
    text: &str,
    ctx: CjkContext,
    color: u32,
) {
    let mut x = start_x;
    for run in runs_of(text) {
        let Some(slice) = text.get(run.start..run.end) else {
            continue;
        };
        let role = role_for(run.class, ctx);
        let Some(font) = fonts.handle(role).or_else(|| fonts.handle(FontRole::Latin)) else {
            continue;
        };
        let metrics = fonts.metrics(role);
        let draw_y = baseline_y - metrics.ascent;
        draw_text(mem, font, x, draw_y, slice, color);
        if let Some(screen) = dc {
            x += text_width(screen, font, slice);
        }
    }
}

fn measure_chip_text(dc: &ScreenDc, fonts: &FontSet, text: &str, ctx: CjkContext) -> i32 {
    let mut total = 0;
    for run in runs_of(text) {
        let Some(slice) = text.get(run.start..run.end) else {
            continue;
        };
        let role = role_for(run.class, ctx);
        if let Some(font) = fonts.handle(role).or_else(|| fonts.handle(FontRole::Latin)) {
            total += text_width(dc, font, slice);
        }
    }
    total
}

fn measure_badge_slot(
    dc: &ScreenDc,
    fonts_opt: &mut Option<FontSet>,
    label: &str,
    pad_x: i32,
    ctx: CjkContext,
) -> i32 {
    if let Some(fonts) = fonts_opt.as_mut() {
        fonts.ensure_roles_for_text(dc, label, ctx);
    }
    let tw = fonts_opt
        .as_ref()
        .map_or(24, |f| measure_chip_text(dc, f, label, ctx));
    1 + pad_x + tw + pad_x
}

pub(crate) fn cjk_context_for_lang(lang: Language) -> CjkContext {
    match lang {
        Language::Ja => CjkContext::Ja,
        Language::Ko => CjkContext::Ko,
        Language::Vi | Language::En | Language::Zh => CjkContext::Zh,
    }
}

fn target_badge(lang: Language) -> &'static str {
    match lang {
        Language::Vi => "VI",
        Language::En => "EN",
        Language::Ja => "JA",
        Language::Ko => "KO",
        Language::Zh => "ZH",
    }
}
