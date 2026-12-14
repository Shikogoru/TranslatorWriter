use tw_core::CjkContext;
use tw_ui_win::font::{FontRole, Metrics};
use tw_ui_win::text_layout::{caret_point, hit_test, layout_text, TextMeasurer};

struct FakeMeasurer;

impl TextMeasurer for FakeMeasurer {
    fn metrics(&self, _role: FontRole) -> Metrics {
        Metrics {
            ascent: 12,
            descent: 4,
        }
    }

    fn width(&self, _role: FontRole, text: &str) -> i32 {
        (text.chars().count() as i32) * 10
    }
}

#[test]
fn caret_at_line_start_and_end() {
    let m = FakeMeasurer;
    let text = "abc\n中文";
    let layout = layout_text(text, &m, CjkContext::Zh);

    assert_eq!(caret_point(&layout, 0), (0, 0, 16));
    assert_eq!(caret_point(&layout, 3), (30, 0, 16));
    assert_eq!(caret_point(&layout, 4), (0, 16, 16));
    assert_eq!(caret_point(&layout, text.len()), (20, 16, 16));
}

#[test]
fn hit_test_roundtrip_matches_caret_offsets() {
    let m = FakeMeasurer;
    let text = "Xin chào\nTôi viết 中文";
    let layout = layout_text(text, &m, CjkContext::Zh);

    for (idx, _) in text.char_indices() {
        let (x, y, _) = caret_point(&layout, idx);
        assert_eq!(hit_test(&layout, x, y), idx);
    }
    let (end_x, end_y, _) = caret_point(&layout, text.len());
    assert_eq!(hit_test(&layout, end_x, end_y), text.len());
}

#[test]
fn mixed_script_line_baseline_is_12() {
    let m = FakeMeasurer;
    let layout = layout_text("Tôi viết 我喜欢中文", &m, CjkContext::Zh);

    assert_eq!(layout.lines.len(), 1);
    assert_eq!(layout.lines[0].baseline, 12);
    assert_eq!(layout.lines[0].height(), 16);
    assert!(layout.lines[0].runs.len() >= 2);
}

#[test]
fn empty_text_and_empty_line_layout() {
    let m = FakeMeasurer;
    let empty = layout_text("", &m, CjkContext::Zh);
    assert_eq!(empty.lines.len(), 1);
    assert_eq!(caret_point(&empty, 0), (0, 0, 16));
    assert_eq!(hit_test(&empty, 50, 50), 0);

    let with_blank = layout_text("a\n\nb", &m, CjkContext::Zh);
    assert_eq!(with_blank.lines.len(), 3);
    assert_eq!(with_blank.lines[1].width, 0);
    assert_eq!(caret_point(&with_blank, 2), (0, 16, 16));
    assert_eq!(hit_test(&with_blank, 5, 20), 2);
}

#[test]
fn help_text_contains_tab_and_global_hotkey() {
    let text = tw_ui_win::help_text();
    assert!(text.contains("Tab"));
    assert!(text.contains("Ctrl+Alt+Space"));
}
