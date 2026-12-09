use crate::font::mul_div;

pub fn max_width(work_w: i32, dpi: u32) -> i32 {
    let dpi = dpi.max(1);
    let min_w = mul_div(360, dpi, 96);
    let cap_w = mul_div(1100, dpi, 96);
    let margin = mul_div(32, dpi, 96);
    let floor_w = mul_div(240, dpi, 96);
    if work_w <= 0 {
        return min_w.max(floor_w);
    }
    let target = ((i64::from(work_w) * 3) / 5) as i32;
    let clamped = target.clamp(min_w, cap_w);
    let fitted = clamped.min(work_w - margin);
    fitted.max(floor_w).min(work_w)
}

pub fn max_lines(work_h: i32, line_h: i32) -> usize {
    if work_h <= 0 {
        return 1;
    }
    let lh = i64::from(line_h.max(1));
    let budget = (i64::from(work_h) * 35) / 100;
    (budget / lh).clamp(1, 3) as usize
}

pub fn effective_pt(work_w: i32, configured: u32) -> u32 {
    let adjusted = if work_w < 1024 {
        configured.min(10)
    } else if work_w < 1280 {
        configured.min(11)
    } else {
        configured
    };
    adjusted.clamp(9, 16)
}

pub fn bar_height(work_h: i32, used_lines: usize, line_h: i32, single_h: i32, dpi: u32) -> i32 {
    let raw_h = if used_lines <= 1 {
        single_h.max(line_h + 4)
    } else {
        (used_lines as i32) * line_h + mul_div(4, dpi, 96).max(4)
    };
    if work_h > 0 {
        let max_h = (((i64::from(work_h) * 35) / 100) as i32).max(1);
        raw_h.min(max_h)
    } else {
        raw_h
    }
}
