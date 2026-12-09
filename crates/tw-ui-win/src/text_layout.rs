use tw_core::{cjk_context, runs_of, CjkContext};

use crate::font::{role_for, FontRole, Metrics};

pub trait TextMeasurer {
    fn metrics(&self, role: FontRole) -> Metrics;
    fn width(&self, role: FontRole, text: &str) -> i32;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedRun {
    pub start: usize,
    pub end: usize,
    pub role: FontRole,
    pub x: i32,
    pub width: i32,
    char_xs: Vec<(usize, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutLine {
    pub start: usize,
    pub end: usize,
    pub top: i32,
    pub baseline: i32,
    pub ascent: i32,
    pub descent: i32,
    pub width: i32,
    pub runs: Vec<PlacedRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub lines: Vec<LayoutLine>,
    pub max_width: i32,
    pub total_height: i32,
}

impl LayoutLine {
    pub fn height(&self) -> i32 {
        self.ascent + self.descent
    }

    pub fn x_at(&self, pos: usize) -> i32 {
        if pos <= self.start {
            return 0;
        }
        if pos >= self.end {
            return self.width;
        }
        for run in &self.runs {
            if pos <= run.start {
                return run.x;
            }
            if pos < run.end {
                return run.x_at(pos);
            }
        }
        self.width
    }
}

impl PlacedRun {
    fn x_at(&self, pos: usize) -> i32 {
        let mut prev = 0;
        for &(byte_pos, end_x) in &self.char_xs {
            if pos <= byte_pos {
                return if pos < byte_pos {
                    self.x + prev
                } else {
                    self.x + end_x
                };
            }
            prev = end_x;
        }
        self.x + self.width
    }
}

pub fn layout_text(text: &str, m: &dyn TextMeasurer, ctx: CjkContext) -> Layout {
    let mut lines = Vec::new();
    let mut top = 0;
    let mut max_width = 0;

    for (line_start, line_end, line_text) in split_hard_lines(text) {
        let line_ctx = match cjk_context(line_text) {
            CjkContext::Zh => ctx,
            specific => specific,
        };
        let mut runs = Vec::new();
        let mut x = 0;
        let mut ascent = 0;
        let mut descent = 0;

        for raw_run in runs_of(line_text) {
            let role = role_for(raw_run.class, line_ctx);
            let rm = m.metrics(role);
            ascent = ascent.max(rm.ascent);
            descent = descent.max(rm.descent);

            let run_slice = line_text.get(raw_run.start..raw_run.end).unwrap_or("");
            let (width, char_xs) = measure_run_xs(m, role, run_slice, line_start + raw_run.start);
            runs.push(PlacedRun {
                start: line_start + raw_run.start,
                end: line_start + raw_run.end,
                role,
                x,
                width,
                char_xs,
            });
            x += width;
        }

        if runs.is_empty() {
            let lm = m.metrics(FontRole::Latin);
            ascent = lm.ascent;
            descent = lm.descent;
        }

        let baseline = top + ascent;
        let height = ascent + descent;
        max_width = max_width.max(x);
        lines.push(LayoutLine {
            start: line_start,
            end: line_end,
            top,
            baseline,
            ascent,
            descent,
            width: x,
            runs,
        });
        top += height;
    }

    Layout {
        lines,
        max_width,
        total_height: top,
    }
}

fn split_hard_lines(text: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (idx, ch) in text.char_indices() {
        if ch == '\n' {
            let slice = text.get(start..idx).unwrap_or("");
            out.push((start, idx, slice));
            start = idx + 1;
        }
    }
    let tail = text.get(start..).unwrap_or("");
    out.push((start, text.len(), tail));
    out
}

fn measure_run_xs(
    m: &dyn TextMeasurer,
    role: FontRole,
    run_text: &str,
    abs_start: usize,
) -> (i32, Vec<(usize, i32)>) {
    let char_count = run_text.chars().count();
    let mut char_xs = Vec::with_capacity(char_count);
    // Dòng ngắn đo prefix từng ký tự để khớp tuyệt đối GDI; dòng rất dài cộng từng đoạn để giữ O(n).
    if char_count <= 256 {
        let mut last_w = 0;
        for (idx, ch) in run_text.char_indices() {
            let rel_end = idx + ch.len_utf8();
            let prefix = run_text.get(..rel_end).unwrap_or(run_text);
            last_w = m.width(role, prefix);
            char_xs.push((abs_start + rel_end, last_w));
        }
        (last_w, char_xs)
    } else {
        let mut x = 0;
        for (idx, ch) in run_text.char_indices() {
            let rel_end = idx + ch.len_utf8();
            let piece = run_text.get(idx..rel_end).unwrap_or("");
            x += m.width(role, piece);
            char_xs.push((abs_start + rel_end, x));
        }
        (x, char_xs)
    }
}

pub fn caret_point(layout: &Layout, pos: usize) -> (i32, i32, i32) {
    let Some(first) = layout.lines.first() else {
        return (0, 0, 16);
    };
    if pos <= first.start {
        return (0, first.top, first.height());
    }
    for line in &layout.lines {
        if pos <= line.end {
            return (line.x_at(pos), line.top, line.height());
        }
    }
    let Some(last) = layout.lines.last() else {
        return (0, 0, 16);
    };
    (last.width, last.top, last.height())
}

pub fn hit_test(layout: &Layout, x: i32, y: i32) -> usize {
    let Some(first) = layout.lines.first() else {
        return 0;
    };
    let line = if y < first.top {
        first
    } else {
        layout
            .lines
            .iter()
            .find(|l| y < l.top + l.height())
            .unwrap_or_else(|| layout.lines.last().unwrap_or(first))
    };

    if x <= 0 || line.runs.is_empty() {
        return line.start;
    }
    if x >= line.width {
        return line.end;
    }

    for run in &line.runs {
        if x <= run.x {
            return run.start;
        }
        if x < run.x + run.width {
            let mut prev_pos = run.start;
            let mut prev_x = run.x;
            for &(end_pos, rel_end_x) in &run.char_xs {
                let end_x = run.x + rel_end_x;
                if x < end_x {
                    let mid = prev_x + (end_x - prev_x) / 2;
                    return if x < mid { prev_pos } else { end_pos };
                }
                prev_pos = end_pos;
                prev_x = end_x;
            }
            return run.end;
        }
    }
    line.end
}
