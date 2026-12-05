# WallDrop

**Từ link Workshop đến thư viện wallpaper.** App Windows nhẹ viết bằng Rust/Tauri 2, giao diện Liquid Glass, hỗ trợ tiếng Việt và tiếng Anh.

[Tải bản Windows](https://github.com/Manh2k5QH/WallDrop/releases) · [English](README.md) · [Báo lỗi](https://github.com/Manh2k5QH/WallDrop/issues)

![Giao diện tiếng Việt](docs/assets/desktop-vi.png)

*Ảnh giao diện với đường dẫn mẫu và dữ liệu hàng đợi minh họa.*

## Dùng ngay

1. Vào Releases, tải **WallDrop-Setup.exe** để cài đặt, hoặc **WallDrop.exe** để chạy trực tiếp.
2. Chọn **Cài vào app** hoặc **Chỉ tải về**.
3. Xác nhận thư mục app tự dò hoặc bấm **Chọn thư mục**. Mỗi chế độ nhớ nơi lưu riêng.
4. Dán link Steam Workshop hoặc ID của một wallpaper, bấm **Tải wallpaper**.
5. Khi hoàn tất, mở thư mục hoặc lưu ZIP. Nếu lưu vào thư viện Wallpaper Engine, làm mới danh sách wallpaper.

App tự dò thư viện Steam và các thư mục portable thông dụng. Nếu chọn thư mục gốc Wallpaper Engine có `projects/myprojects`, app tự chọn thư mục con đó. Project được đặt trong thư mục mang tên ID; app báo trùng thay vì ghi đè. Đổi nơi lưu chỉ ảnh hưởng các lượt tải mới.

## Những gì đã có

- Nút **VI / EN**, giữ lựa chọn khi mở lại.
- Hai chế độ lưu độc lập, luôn hiển thị đích trước khi tải.
- Tự dò hoặc chọn thư mục bằng hộp thoại Windows.
- Hàng đợi, tiến trình, hủy, thử lại, mở thư mục và xuất ZIP.
- Hỗ trợ Scene, Video, Web; kiểm tra cấu trúc và đường dẫn ZIP.
- Giảm độ trong suốt và hỗ trợ tùy chọn giảm chuyển động của hệ thống.

## Giới hạn cần biết

Đây là bản thử nghiệm **v0.1.0**. App thử song song Steam Direct và GGNetwork; các CDN GGNetwork cũng chạy song song. Nguồn có thể thiếu item, yêu cầu xác minh/đăng nhập hoặc cung cấp bản cũ. Không cam kết tải được mọi wallpaper hay đủ mọi dependency. Chưa hỗ trợ Collection/Application. Kiểm tra cấu trúc không thay thế quét mã độc; Web wallpaper có thể chứa JavaScript.

Bộ cài khoảng **1,83 MiB**, EXE khoảng **4,74 MiB**, chưa tính WebView2 của hệ thống. Bản phát hành hiện dành cho Windows x64 và chưa ký số. Bộ cài có thể tải WebView2 nếu máy thiếu; chưa hoàn tất kiểm tra trên máy Windows sạch.

## Dữ liệu và quyền riêng tư

Link hoặc ID được gửi tới Steam/GGNetwork để tìm file. Đường dẫn lưu trên máy không được gửi tới nguồn tải. App không yêu cầu hoặc nhúng tài khoản Steam.

Thiết lập, lịch sử và ZIP cache nằm tại `%LOCALAPPDATA%/app.walldrop.desktop/state`. Project ở thư mục bạn chọn. Thoát app sẽ dừng lượt tải đang chạy; mở lại để thử lại.

## Phát triển và đóng góp

Xem [README tiếng Anh](README.md#build-from-source) để cài Node.js, Rust MSVC, C++ Build Tools, WebView2 và chạy mã nguồn. [CONTRIBUTING.md](CONTRIBUTING.md) hướng dẫn gửi PR; [ghi chú kiểm chứng](docs/validation.md) nêu phạm vi đã kiểm tra.

Mã nguồn và tài sản gốc của WallDrop dùng giấy phép [MIT](LICENSE). Giấy phép không bao gồm wallpaper của bên thứ ba. WallDrop hoạt động độc lập, không trực thuộc Valve, Wallpaper Engine hay GGNetwork. Hãy sử dụng nội dung trong phạm vi được cho phép.

## Một lối chạy desktop thống nhất

Ở thư mục gốc, `start.bat` và `npm start` đều mở `dist/WallDrop.exe`, không khởi động web server. `npm run setup` cài dependency desktop; `npm run dev` mở Tauri ở chế độ phát triển; `npm run build` tạo và cập nhật EXE/bộ cài trong `dist/`. Mã giao diện duy nhất nằm tại `desktop/frontend/`; `desktop/ui/` là bản sinh tự động. Bản web cũ được lưu trữ riêng ngoài mã nguồn công khai.

Chi tiết khảo sát nguồn và giới hạn thực tế: [docs/providers.md](docs/providers.md).
