use crate::ffi::Rect;
use crate::font::mul_div;

const CARET_GAP_PX_96: u32 = 4;

// Neo thanh ứng viên dưới caret; lật lên trên khi chạm mép dưới và kẹp vào vùng làm việc.
pub fn place_bar(caret: Rect, work: Rect, dpi: u32, bar_w: i32, bar_h: i32) -> (i32, i32) {
    let gap = mul_div(CARET_GAP_PX_96, dpi.max(1), 96);

    let mut x = caret.left;
    if x + bar_w > work.right {
        x = work.right - bar_w;
    }
    if x < work.left {
        x = work.left;
    }

    let below_y = caret.bottom + gap;
    let y = if below_y + bar_h <= work.bottom {
        below_y
    } else {
        let above_y = caret.top - bar_h - gap;
        let max_y = (work.bottom - bar_h).max(work.top);
        above_y.clamp(work.top, max_y)
    };

    (x, y)
}
