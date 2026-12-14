use crate::ffi::{
    self, Handle, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, CBS_DROPDOWNLIST, IDOK, WS_CHILD, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};

use super::{
    format_preview, lang_index, DialogControls, SettingsSnapshot, UiFonts, BAR_FONT_PT_MAX,
    BAR_FONT_PT_MIN, IDC_AUTO, IDC_AUTOSTART, IDC_BAR_FONT_PT, IDC_FALLBACK, IDC_MY_LANG,
    IDC_PARTNER_LANG, IDC_PREVIEW_READ, IDC_PREVIEW_REPLY, IDC_READ_SOURCE, IDC_TOPMOST, IDC_WARN,
    LANG_OPTIONS,
};

pub(super) fn scale(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

#[derive(Clone, Copy)]
struct UiCtx {
    parent: Handle,
    dpi: u32,
}

fn add_label(
    ctx: UiCtx,
    font: Handle,
    text: &str,
    rect: (i32, i32, i32, i32),
    id: usize,
) -> Result<Handle, u32> {
    let (x, y, w, h) = rect;
    let ctrl = ffi::create_win_ex(
        0,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE,
        (
            scale(x, ctx.dpi),
            scale(y, ctx.dpi),
            scale(w, ctx.dpi),
            scale(h, ctx.dpi),
        ),
        ctx.parent,
        id,
    )?;
    ffi::set_control_font(ctrl, font);
    Ok(ctrl)
}

fn add_check(
    ctx: UiCtx,
    font: Handle,
    text: &str,
    y: i32,
    id: usize,
    checked: bool,
) -> Result<Handle, u32> {
    let ctrl = ffi::create_win_ex(
        0,
        "BUTTON",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
        (
            scale(20, ctx.dpi),
            scale(y, ctx.dpi),
            scale(408, ctx.dpi),
            scale(18, ctx.dpi),
        ),
        ctx.parent,
        id,
    )?;
    ffi::set_control_font(ctrl, font);
    ffi::button_set_check(ctrl, checked);
    Ok(ctrl)
}

fn add_lang_combo(
    ctx: UiCtx,
    font: Handle,
    y: i32,
    h: i32,
    id: usize,
    include_auto: bool,
    selected: usize,
) -> Result<Handle, u32> {
    let ctrl = ffi::create_win_ex(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL,
        (
            scale(270, ctx.dpi),
            scale(y, ctx.dpi),
            scale(158, ctx.dpi),
            scale(h, ctx.dpi),
        ),
        ctx.parent,
        id,
    )?;
    ffi::set_control_font(ctrl, font);
    if include_auto {
        ffi::combo_add_string(ctrl, "Tự nhận");
    }
    for &(_, label) in &LANG_OPTIONS {
        ffi::combo_add_string(ctrl, label);
    }
    ffi::combo_set_cur_sel(ctrl, selected);
    Ok(ctrl)
}

fn add_font_pt_combo(ctx: UiCtx, font: Handle, y: i32, selected_pt: u32) -> Result<Handle, u32> {
    let ctrl = ffi::create_win_ex(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL,
        (
            scale(270, ctx.dpi),
            scale(y, ctx.dpi),
            scale(158, ctx.dpi),
            scale(200, ctx.dpi),
        ),
        ctx.parent,
        IDC_BAR_FONT_PT,
    )?;
    ffi::set_control_font(ctrl, font);
    for pt in BAR_FONT_PT_MIN..=BAR_FONT_PT_MAX {
        ffi::combo_add_string(ctrl, &pt.to_string());
    }
    let idx = selected_pt
        .clamp(BAR_FONT_PT_MIN, BAR_FONT_PT_MAX)
        .saturating_sub(BAR_FONT_PT_MIN) as usize;
    ffi::combo_set_cur_sel(ctrl, idx);
    Ok(ctrl)
}

pub(super) fn build_controls(
    hwnd: Handle,
    dpi: u32,
    initial: &SettingsSnapshot,
    icons: (Handle, Handle),
    fonts: UiFonts,
) -> Result<DialogControls, u32> {
    let ctx = UiCtx { parent: hwnd, dpi };
    let normal = fonts.normal_or_default();
    let bold = fonts.bold_or_default();
    let small = fonts.small_or_default();

    let _ = add_label(ctx, bold, "Ngôn ngữ", (14, 8, 414, 16), 0)?;
    let _ = add_label(ctx, normal, "Của tôi:", (20, 28, 240, 18), 0)?;
    let my_combo = add_lang_combo(
        ctx,
        normal,
        25,
        180,
        IDC_MY_LANG,
        false,
        lang_index(initial.my_lang),
    )?;

    let _ = add_label(ctx, normal, "Đối phương:", (20, 52, 240, 18), 0)?;
    let partner_combo = add_lang_combo(
        ctx,
        normal,
        49,
        180,
        IDC_PARTNER_LANG,
        false,
        lang_index(initial.partner_lang),
    )?;

    let _ = add_label(ctx, normal, "Nguồn khi đọc:", (20, 76, 240, 18), 0)?;
    let read_sel = initial.read_source.map_or(0, |lang| lang_index(lang) + 1);
    let read_combo = add_lang_combo(ctx, normal, 73, 200, IDC_READ_SOURCE, true, read_sel)?;

    let (read_text, reply_text) =
        format_preview(initial.my_lang, initial.partner_lang, initial.read_source);
    let preview_read = add_label(ctx, small, &read_text, (20, 99, 408, 15), IDC_PREVIEW_READ)?;
    let preview_reply = add_label(
        ctx,
        small,
        &reply_text,
        (20, 114, 408, 15),
        IDC_PREVIEW_REPLY,
    )?;

    let _ = add_label(ctx, bold, "Hành vi", (14, 134, 414, 16), 0)?;
    let auto_check = add_check(
        ctx,
        normal,
        "Tự động dịch khi bôi đen",
        152,
        IDC_AUTO,
        initial.auto_on_select,
    )?;
    let topmost_check = add_check(
        ctx,
        normal,
        "Luôn nổi trên cùng",
        171,
        IDC_TOPMOST,
        initial.always_on_top,
    )?;
    let autostart_check = add_check(
        ctx,
        normal,
        "Khởi động cùng Windows",
        190,
        IDC_AUTOSTART,
        initial.autostart,
    )?;
    let fallback_check = add_check(
        ctx,
        normal,
        "Dự phòng Bing khi Google lỗi",
        209,
        IDC_FALLBACK,
        initial.fallback_enabled,
    )?;
    let _ = add_label(
        ctx,
        small,
        "Gửi văn bản tới Microsoft khi Google lỗi; áp dụng sau khi khởi động lại",
        (36, 227, 396, 15),
        0,
    )?;

    let _ = add_label(ctx, bold, "Giao diện", (14, 246, 414, 16), 0)?;
    let _ = add_label(ctx, normal, "Cỡ chữ thanh:", (20, 266, 240, 18), 0)?;
    let bar_font_combo = add_font_pt_combo(ctx, normal, 263, initial.bar_font_pt)?;
    let _ = add_label(
        ctx,
        normal,
        "Phím tắt: Ctrl+Alt+Space",
        (20, 289, 408, 16),
        0,
    )?;

    let _ = add_label(ctx, bold, "Hướng dẫn", (14, 309, 414, 16), 0)?;
    let _ = add_label(
        ctx,
        small,
        "Bôi đen chữ → Ctrl+Alt+Space để đọc/ trả lời",
        (20, 326, 414, 14),
        0,
    )?;
    let _ = add_label(
        ctx,
        small,
        "Enter/Tab: sao chép · Shift+Enter: thay vùng chọn · Esc: đóng",
        (20, 340, 414, 14),
        0,
    )?;
    let _ = add_label(
        ctx,
        small,
        "Chuột phải icon tray để mở Cài đặt",
        (20, 354, 414, 14),
        0,
    )?;

    let warn_label = add_label(ctx, small, "", (14, 369, 328, 14), IDC_WARN)?;
    let footer_text = concat!("Shikogoru · v", env!("CARGO_PKG_VERSION"));
    let _ = add_label(ctx, small, footer_text, (14, 383, 240, 15), 0)?;

    let close_btn = ffi::create_win_ex(
        0,
        "BUTTON",
        "Đóng",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
        (
            scale(348, dpi),
            scale(374, dpi),
            scale(80, dpi),
            scale(24, dpi),
        ),
        hwnd,
        IDOK as usize,
    )?;
    ffi::set_control_font(close_btn, normal);

    Ok(DialogControls {
        my_combo,
        partner_combo,
        read_combo,
        auto_check,
        topmost_check,
        autostart_check,
        fallback_check,
        bar_font_combo,
        preview_read,
        preview_reply,
        warn_label,
        initial_fallback: initial.fallback_enabled,
        icons,
        fonts,
    })
}
