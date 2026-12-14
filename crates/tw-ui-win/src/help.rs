pub fn help_text() -> String {
    [
        "Tab: nhận bản dịch",
        "Enter: xuống dòng",
        "Esc: đóng thanh gợi ý",
        "Ctrl+Z / Ctrl+Y: hoàn tác / làm lại",
        "Ctrl+S / Ctrl+O: lưu / mở",
        "Ctrl+Space: đổi cặp ngôn ngữ",
        "Ctrl+Alt+Space: dịch vùng chọn trong app khác (TranslatorWriter)",
    ]
    .join("\n")
}
