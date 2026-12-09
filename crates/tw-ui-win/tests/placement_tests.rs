use tw_ui_win::bar_metrics::{effective_pt, max_lines, max_width};
use tw_ui_win::placement::place_bar;
use tw_ui_win::{wrap_cjk, wrap_words, Rect};

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn below_caret_default() {
    let work = rect(0, 0, 1920, 1040);
    let caret = rect(120, 200, 121, 220);
    assert_eq!(place_bar(caret, work, 96, 200, 26), (120, 224));
}

#[test]
fn flips_above_at_bottom_edge() {
    let work = rect(0, 0, 1920, 1040);
    let caret = rect(300, 1005, 301, 1025);
    assert_eq!(place_bar(caret, work, 96, 200, 26), (300, 975));
}

#[test]
fn clamps_right_edge() {
    let work = rect(0, 0, 1920, 1040);
    let caret = rect(1850, 100, 1851, 120);
    assert_eq!(place_bar(caret, work, 96, 200, 26), (1720, 124));
}

#[test]
fn clamps_left_edge_and_narrow_work() {
    let work = rect(100, 50, 250, 800);
    let caret = rect(80, 100, 81, 120);
    assert_eq!(place_bar(caret, work, 96, 200, 26), (100, 124));
}

#[test]
fn scales_gap_at_dpi_144() {
    let work = rect(0, 0, 1920, 1040);
    let caret = rect(200, 300, 202, 330);
    assert_eq!(place_bar(caret, work, 144, 300, 39), (200, 336));
}

#[test]
fn scales_gap_at_dpi_192() {
    let work = rect(0, 0, 1920, 1040);
    let caret = rect(200, 1000, 202, 1030);
    assert_eq!(place_bar(caret, work, 192, 400, 52), (200, 940));
}

#[test]
fn wrap_words_ascii_splits_and_ellipsizes() {
    assert_eq!(
        wrap_words("hello world foo bar baz", 11),
        vec!["hello world", "foo bar baz"]
    );
    let long = "alpha beta gamma delta epsilon zeta eta theta";
    let wrapped = wrap_words(long, 12);
    assert_eq!(wrapped.len(), 3);
    assert!(wrapped[2].ends_with('…'));
    assert!(wrapped.iter().all(|l| l.chars().count() <= 12));
}

#[test]
fn wrap_cjk_splits_by_char_and_ellipsizes() {
    assert_eq!(
        wrap_cjk("你好世界欢迎来到这里", 4),
        vec!["你好世界", "欢迎来到", "这里"]
    );
    let wrapped = wrap_cjk("你好世界欢迎来到这里谢谢大家", 4);
    assert_eq!(wrapped.len(), 3);
    assert!(wrapped[2].ends_with('…'));
    assert!(wrapped.iter().all(|l| l.chars().count() <= 4));
}

#[test]
fn bar_metrics_effective_pt_below_1280() {
    assert_eq!(effective_pt(1200, 12), 11);
    assert_eq!(effective_pt(1279, 16), 11);
    assert_eq!(effective_pt(1280, 12), 12);
    assert_eq!(effective_pt(1366, 12), 12);
}

#[test]
fn bar_metrics_effective_pt_wide_2560() {
    assert_eq!(effective_pt(2560, 12), 12);
    assert_eq!(effective_pt(2560, 16), 16);
    assert_eq!(effective_pt(2560, 20), 16);
    assert_eq!(effective_pt(2560, 8), 9);
}

#[test]
fn bar_metrics_effective_pt_below_1024() {
    assert_eq!(effective_pt(1023, 12), 10);
    assert_eq!(effective_pt(800, 16), 10);
    assert_eq!(effective_pt(1024, 12), 11);
}

#[test]
fn bar_metrics_max_width_and_max_lines_bounds() {
    for &dpi in &[96u32, 120, 144] {
        for &work_w in &[200i32, 300, 800, 1366, 1920, 2560] {
            let mw = max_width(work_w, dpi);
            assert!(mw <= work_w, "dpi={dpi} work_w={work_w} mw={mw}");
            let cap = ((i64::from(1100) * i64::from(dpi) + 48) / 96) as i32;
            assert!(mw <= cap, "dpi={dpi} work_w={work_w} mw={mw} cap={cap}");
            if work_w >= 1024 {
                assert!(mw <= (work_w * 3) / 5);
            }
        }
    }
    assert_eq!(max_lines(768, 22), 3);
    assert_eq!(max_lines(160, 22), 2);
    assert_eq!(max_lines(100, 30), 1);
    assert_eq!(max_lines(40, 0), 3);
}
