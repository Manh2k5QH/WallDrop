# WallDrop cho Windows

Ứng dụng Rust/Tauri, giao diện Liquid Glass với nút **VI / EN**. Bản phát hành không cần cài Node.js hay Rust. Windows cần WebView2; bộ cài hỗ trợ tải runtime khi máy còn thiếu.

## Sử dụng

1. Chọn **Cài vào app** để lưu thẳng vào thư mục project của Wallpaper Engine, hoặc **Chỉ tải về** để nhận thư mục và tùy chọn lưu ZIP.
2. App tự dò thư viện Steam và các bản portable thông dụng. Bấm **Dùng thư mục này**, hoặc **Chọn thư mục** để chọn bằng hộp thoại Windows. Nơi lưu luôn hiển thị trước khi tải; mỗi chế độ nhớ lựa chọn riêng.
3. Dán link Steam Workshop hoặc ID và bấm **Tải wallpaper**.
4. Khi hoàn tất, mở thư mục hoặc bấm **Lưu ZIP**. Với chế độ cài vào thư viện, làm mới danh sách trong Wallpaper Engine.

Nếu chọn thư mục gốc Wallpaper Engine có `projects/myprojects`, app tự chọn thư mục con đó. Project được lưu dưới tên ID; app báo trùng nếu thư mục đã có sẵn. Đổi nơi lưu chỉ ảnh hưởng lượt tải mới.

## Giới hạn

Nguồn công khai hiện tại là GGNetwork. Hỗ trợ gói Scene, Video và Web có project hợp lệ; không hỗ trợ Collection hoặc Application. Nguồn có thể thiếu item, lỗi kết nối hoặc cung cấp bản cũ. Không cam kết tải được mọi wallpaper, mọi dependency hoặc đã chạy thử tất cả trong Wallpaper Engine.

App không gửi thư mục máy lên nguồn tải. Link Workshop được gửi tới Steam/GGNetwork để tìm file. Không nhúng tài khoản Steam hay thông tin đăng nhập. Web wallpaper có thể chứa JavaScript; WallDrop kiểm tra cấu trúc gói, không phải trình quét nội dung độc hại.

Lịch sử, thiết lập và ZIP được giữ trong thư mục dữ liệu riêng của app (`%LOCALAPPDATA%/app.walldrop.desktop/state`). Project nằm ở nơi người dùng chọn. Có thể xóa ZIP cache sau khi đã lưu bản cần dùng. Thoát app sẽ dừng lượt đang chạy; mở lại cho phép thử lại.

## Phát triển

Cần Node.js, Rust MSVC, Microsoft C++ Build Tools và WebView2. Chạy `npm ci`, rồi `npm run dev`. `npm run build` tạo EXE và bộ cài NSIS ở `src-tauri/target/release/`.

Kiểm tra logic: `cargo test --manifest-path src-tauri/Cargo.toml`. Bài mạng tùy chọn: `cargo test --manifest-path src-tauri/Cargo.toml live_rust_video -- --ignored --nocapture`. Bài dò thư mục đọc `WALLDROP_EXPECTED_ENGINE`, không ghi vào thư viện đó.

Chỉ chia sẻ EXE/bộ cài đã kiểm tra. Không đóng gói `target`, `node_modules`, dữ liệu người dùng, file wallpaper thử, build-tools, bản chụp review hoặc tài liệu hướng dẫn AI cá nhân.
