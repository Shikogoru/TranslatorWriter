# TranslatorWriter

TranslatorWriter: Một ứng dụng đơn giản viết bằng Rust cho phép dịch khi copy text, kéo chuột chọn vùng, và khi gõ văn bản trên Windows

# Ứng dụng:
- TranslatorWriter
- TranslatorInput: Ứng dụng dịch trực tiếp khi gõ, nhưng chỉ hoạt động trong cửa sổ (dành cho ai ngại mở Google Dịch)


## Tính năng

- **5 ngôn ngữ:** Tiếng Việt (`vi`), tiếng Anh (`en`), tiếng Nhật (`ja`), tiếng Hàn (`ko`), tiếng Trung giản thể (`zh-CN`).
- **Tự động xác định hướng dịch (Đọc / Phản hồi):** Tự động nhận diện ngôn ngữ nguồn (bao gồm cả các từ khóa tiếng Việt không dấu); chuyển đổi linh hoạt giữa chế độ Đọc (`ngôn ngữ nguồn -> ngôn ngữ của bạn`) và chế độ Phản hồi (`ngôn ngữ của bạn -> ngôn ngữ đối phương`), đồng thời bỏ qua các thao tác kéo chuột vô ý.
1. Tải xuống `TranslatorWriter-0.1.0-win64-setup.zip` từ GitHub Releases và giải nén tệp.
2. Chạy `install.cmd` (chương trình sẽ được cài đặt vào `%LOCALAPPDATA%\Programs\TranslatorWriter`)
- Các tùy chọn bổ sung: `powershell -ExecutionPolicy Bypass -File install.ps1 [-TargetDir <đường_dẫn>] [-NoAutostart] [-DesktopShortcut]`.
3. **Gỡ cài đặt:** chạy `uninstall.cmd` (hoặc `uninstall.ps1 [-PurgeData]`). Theo mặc định, thư mục `%APPDATA%\TranslatorWriter` (chứa `config.ini` và các tệp nhật ký) sẽ được giữ lại, trừ khi bạn sử dụng tham số `-PurgeData`.
4. ** Portable:** bạn cũng có thể giải nén `TranslatorWriter-0.1.0-win64.zip` và chạy trực tiếp tệp `TranslatorWriter.exe`. Để cập nhật, hãy thoát ứng dụng từ khay hệ thống, giải nén các tệp mới đè lên thư mục cũ, rồi khởi chạy lại chương trình.

## Xây dựng ngoại tuyến (Build Offline)

Yêu cầu Rust phiên bản ổn định (stable) (sử dụng bộ công cụ MSVC trên Windows 10/11 x64):

```powershell
cargo build --release --offline
cargo test --offline
powershell -ExecutionPolicy Bypass -File scripts/check-arch.ps1
powershell -ExecutionPolicy Bypass -File scripts/check-version.ps1
```

## Phím tắt

| Ngữ cảnh | Phím tắt / Thao tác | Chức năng |
|---|---|---|
| Toàn cục (`TranslatorWriter`) | Kéo chuột chọn vùng (`>= 8px`) | Tự động đọc văn bản nước ngoài tại vị trí thả chuột |
| Toàn cục (`TranslatorWriter`) | `Ctrl+Alt+Space` | Đọc văn bản nước ngoài hoặc phản hồi (Reply) nếu vùng chọn là ngôn ngữ của bạn (`my_lang`) |
| Toàn cục (`TranslatorWriter`) | `Ctrl+Alt+Q` | Thoát ứng dụng (từ khay hệ thống) |
| Thanh gợi ý (Candidate bar) | `Enter` / `Tab` / `Alt+1..9` | Thao tác mặc định (`Đọc -> Sao chép`, `Trả lời -> Thay thế`) |
| Thanh gợi ý | `Shift+Enter` / `Shift+Tab` | Thao tác thay thế (`Đọc -> Thay thế`, `Trả lời -> Sao chép`) |
| Thanh gợi ý | `Esc` / nhấp chuột ra ngoài | Đóng thanh gợi ý mà không thay đổi nội dung trong bộ nhớ tạm (clipboard) hoặc vùng chọn |
| Trình soạn thảo (`TranslatorInput`) | `Tab` / `Enter` / `Ctrl+Z` / `Ctrl+Space` | Xác nhận bản dịch / xuống dòng / hoàn tác (undo) / hoán đổi cặp ngôn ngữ |

## Cấu hình (`%APPDATA%\TranslatorWriter\config.ini`)

| Khóa | Mặc định | Mô tả |
|---|---|---|
| `my_lang` / `partner_lang` | `vi` / `zh-CN` | Ngôn ngữ chính cho chiều Đọc và chiều Trả lời (`vi\|en\|zh-CN\|ja\|ko`) |
| `read_source` | `auto` | Chỉ định ngôn ngữ nguồn cho chiều Đọc (`auto` hoặc 1 trong 5 mã ngôn ngữ) |
| `global_hotkey` | `ctrl+alt+space` | Phím tắt kích hoạt trên toàn hệ thống |
| `auto_on_select` | `true` | Tự động kích hoạt tính năng Đọc sau khi bôi đen văn bản bằng chuột |
| `always_on_top` | `false` | Luôn hiển thị `TranslatorInput` và cửa sổ Cài đặt ở trên cùng |
| `bar_font_pt` | `12` | Kích thước phông chữ cơ bản trên thanh gợi ý (`8..=16`, tự động điều chỉnh nếu màn hình có độ phân giải `<1280px`) |
| `fallback_enabled` | `false` | Cho phép sử dụng Bing Edge làm phương án dự phòng khi Google gặp lỗi hạn mức (quota) hoặc lỗi mạng |
| `source` / `target` / `debounce_ms` / `font_pt` / `hotkey` | `vi` / `zh-CN` / `250` / `12` / `ctrl+space` | Các thiết lập cho trình soạn thảo `TranslatorInput` |

## Quyền riêng tư

- Theo mặc định, văn bản được gửi để dịch sẽ được chuyển trực tiếp đến API công khai của Google Dịch
- Tính năng dự phòng qua Bing Edge bị **vô hiệu hóa theo mặc định**; nếu bạn đặt `fallback_enabled=true` trong tệp `config.ini`, văn bản có thể được gửi đến Microsoft (`edge.microsoft.com`) trong trường hợp Google gặp lỗi.
- Nhật ký (`%APPDATA%\TranslatorWriter\logs)

Em xin cảm ơn mọi người đã dành thời gian ghé thăm và quan tâm repository này!! Rất mong mọi người ủng hộ repository này!.
