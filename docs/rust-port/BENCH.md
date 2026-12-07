# BENCH — Baseline & tối ưu

Quy tắc: **không có baseline C thì Bước 5 không bắt đầu.** Mọi số liệu phải ghi
cột C-baseline trước, cột thay đổi sau. Mỗi tối ưu = 1 commit với bảng trước/sau;
không cải thiện đo được → revert.

Thiết bị đo: ________ (điền model, SoC, RAM, Android version)
Launcher: MojoLauncher ________ (điền version/build)
Scene chuẩn: MC ________, seed `________`, render distance ________, cùng vị trí spawn
Mỗi phép đo: 3 lần × 60s, lấy **trung vị**.

Quy trình cài đặt: xem PLAN.md §5.1 (gỡ một, cài một — không cài song song).
Kiểm tra đang dùng đúng plugin: logcat phải có `Rust-LTW init` khi cài Rust-LTW;
không có dòng này khi cài bản C.

## 1. Baseline bản C (tag `c-baseline`)

| Metric | Giá trị |
|---|---|
| FPS avg / min | / |
| Frame time min / avg / max (ms) | / / |
| Draw calls / frame | |
| Texture uploads / frame | |
| Ring allocs / waits / fallbacks | / / |
| RAM của game (MB) | |
| Shader compile tổng khi load world (s) | |

Cách lấy:
- Bật trong launcher plugin settings: `LTW_STATS`, đặt `LTW_STATS_INTERVAL=5`.
  Ổn định 60s → đọc số từ logcat (`LTW-Stats`).
- Shader compile: bật `LTW_DEBUG`, lọc logcat từ lần vào world; đo thời gian từ
  dòng `glShaderSource`/`LTWShdrWp` đầu tiên đến dòng link cuối cùng.
- RAM: `adb shell dumpsys meminfo <package> | grep TOTAL`.

## 2. Sau port Rust (mỗi phase có ý nghĩa hiệu năng: 2, 4, 5, 8, 9, 11, 13)

| Phase | FPS avg/min | Frame avg/max | Draw/frame | Uploads/frame | RAM | Notes |
|---|---|---|---|---|---|---|
| 0 (C, đối chứng) | | | | | | |
| | | | | | | |

## 3. Từng tối ưu (Bước 5)

Mỗi mục: tên tối ưu — commit — bảng trước/sau — kết luận (keep/revert).
