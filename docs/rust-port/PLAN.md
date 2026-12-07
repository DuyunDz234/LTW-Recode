# PLAN — Port LTW sang Rust

Trạng thái: chờ duyệt. Phân tích: [ANALYSIS.md](ANALYSIS.md). Quy tắc chung: mỗi commit
phải build được; hành vi đổi và port tách commit riêng; đo trước khi tối ưu.

## 0. Quyết định đã chốt (theo duyệt ANALYSIS + trả lời chủ repo)

Amendment duyệt lần 2 (2024, commit này):
- **Baseline trước khi port**: build bản C hiện tại, chủ repo chạy benchmark trên thiết
  bị ARM thật, kết quả ghi vào `BENCH.md`. Phase 0 tạo BENCH.md + template; Bước 5 KHÔNG
  bắt đầu nếu thiếu baseline.
- **armv7**: MojoLauncher còn hỗ trợ arm32 (`NativesExtractor.java:48`: `ARCH_ARM →
  armeabi-v7a`) → giữ armv7. **Probe NEON (đã chạy thật, commit CI-fix 4d1bba7):**
  `core::arch::arm` NEON intrinsics **không stable** trên Rust 1.100.0/armv7-linux-androideabi
  — cả `vld1q_u8`/`vaddq_u8`/`vst1q_u8` đều bị `E0658: unstable library feature
  stdarch_arm_neon_intrinsics` (32 lỗi E0658 trên 6 probe fn). Aarch64 ngược lại: probe 6 fn
  (`vaddq_u8`, `vfmaq_f32`, `vaddvq_u32`, `vmovl_u8`, `vzip1q_u8`, `vqaddq_s16`) build
  `--target aarch64-linux-android` sạch trên stable 1.100.0. → **quyết định:** module pixel
  NEON ở C cho armv7 qua cfg từ đầu; SIMD aarch64 ở Rust được phép (diff-test trước khi
  dùng). Auto-vectorization LLVM vẫn tạo NEON cho armv7 không cần intrinsics.
- **Cài song song: bỏ giả định.** Quy trình test §5.1 "gỡ một, cài một".
- **FFI glsl_optimizer: 1 wrapper cấp phát duy nhất** — `optimizer_alloc`/`optimizer_free`
  bằng allocator C; Rust không bao giờ free chuỗi do C tạo; test wrapper ở phase 11.

| Hạng mục | Quyết định |
|---|---|
| glsl_optimizer | Không port. Link lại như cũ, gọi `optimize_shader()` qua FFI |
| rendererId | **Giữ `opengles3_ltw` tạm thời** — MojoLauncher hardcode tại `app_mojo/.../def/Renderers.java` (5 file tham chiếu). Ghi chú switch 1 dòng sang `opengles3_rustltw` khi launcher cập nhật |
| applicationId / package | Đổi để cài song song: `git.artdeell.rustltw.rendererplugin` (khác rendererId, không xung đột) |
| Tên lib | `librustltw.so`, sửa metadata `renderer`/`rendererGLPath`/`rendererEGLPath` — commit riêng. **Giữ nguyên toàn bộ symbol export `gl*`/`egl*` và entry `proc_init`** |
| End state | B của port-to-rust: Rust core + C shim mỏng là lớp binding vĩnh viễn |

## 1. Kiến trúc build (hỗn hợp C + Rust)

```
ltw/src/main/rust/            ← crate Rust (workspace 1 crate, có thể tách sau)
  Cargo.toml                  crate-type = ["staticlib"] (A) 
  src/lib.rs …
ltw/src/main/tinywrapper/
  rust_shim.c                 ← shim C: giữ proc_init (constructor), bảng export gl*/egl*,
                                gọi vào Rust qua extern "C"; không logic
  CMakeLists.txt              ← orchestrator (xem bên dưới)
```

**Cách build A — CMake là orchestrator (chọn):**

- `cargo ndk -t arm64-v8a -t armeabi-v7a -o <target dir> build --release` tạo
  `libltw_rust.a` (staticlib) mỗi ABI, chạy trước CMake qua task Gradle.
- CMake target mới `rustltw` (thay target `ltw`): `rust_shim.c` + các file C chưa port +
  link `libltw_rust.a` + `glsl_optimizer` + `vgpu_shaderconv` (cho đến khi port xong) +
  version script (đổi tên output `librustltw.so`, giữ nguyên nội dung script).
- Lý do không dùng cargo-ndk build cdylib trực tiếp: phải kéo toàn bộ glsl_optimizer (C++,
  48 MB vendor) qua `cc` crate — đau, mất LTO giữa C++ và Rust, phá luồng Gradle hiện có.
- LTO: CMake đã bật IPO; Rust side `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`,
  `panic = "abort"`. Target CPU: mặc định NDK (baseline ARMv8-A); NEON bật tự nhiên trên
  aarch64; armv7 giữ `-mfpu=neon` như cũ.
- Trong lúc port, các module C chưa port được link vào target `rustltw` và bị xóa dần —
  không bao giờ có hai implementation sống song song ở cùng một commit ngoài thời gian
  diff-test (phase charaterization giữ C trong test harness, không trong shipped lib).
- Shim bắt panic: mọi entry Rust `extern "C"` bọc `catch_unwind` (sau khi panic=abort thì
  catch vô dụng, nhưng trong giai đoạn dev chưa bật abort → bắt rồi trả về giá trị lỗi như
  C cũ; bật abort khi parity xong).

## 2. Toolchain

- Rust stable (channel trong `rust-toolchain.toml`, pin bản), component: rustfmt, clippy.
- `cargo-ndk` cho Android; NDK 28.2.13676358 như hiện tại.
- Targets: **aarch64-linux-android** (chính) + **armv7-linux-androideabi** (launcher vẫn
  build 4 ABI; 2 ABI x86 chỉ build CI, không test).
- bindgen: **không cần** — headers tự viết (GL/gl.h, GLES) quá rộng; các struct FFI nội bộ
  khai tay trong `src/ffi/` (~50 kiểu), kiểm bằng `static_assert` size/align trong test.
- cbindgen: cần duy nhất để sinh header `rust_shim.h` cho shim C (thêm khi module đầu vào
  Rust; giữ header commit trong repo để CMake không phụ thuộc cbindgen runtime).
- Test trên host Linux: CMake Linux build của libltw **vẫn hoạt động** (README có hướng
  dẫn) → dùng làm oracle cho diff-test.

## 3. Thứ tự port (lá trước, lõi sau; mỗi phase = 1–3 commit)

Mỗi phase theo TDD: (1) viết test characterization chạy với oracle C → ghi lại hành vi
thật (kể cả bug, trừ mục 8.2 đã duyệt sửa); (2) port Rust; (3) test vi sai pass;
(4) xóa file C khỏi target `rustltw`.

| # | Phase | Module | Ghi chú |
|---|---|---|---|
| 0 | Scaffold | rust/ crate, CI cargo job, shim khung, **baseline C**: build lib C, tag `c-baseline`, tạo `BENCH.md` template | librustltw.so build được, chưa chứa logic; BENCH.md chờ số thiết bị thật |
| 1 | Lá thuần | env, string_utils, license_notice | diff-test printf/parse env |
| 2 | Map | unordered_map → hashbrown | stress test so kết quả get/put/remove với oracle C |
| 3 | Cache | texcache | key enum→texture giữ nguyên |
| 4 | Stats | stats | atomics, format output giống byte |
| 5 | Pixel | conversion.h + glformats | bảng vector input→output; NEON path có kiểm tra |
| 6 | Unpack | unpack | state shadow, apply delta |
| 7 | Nhỏ | blending, query | |
| 8 | Ring | streamring | fence ordering phải khớp |
| 9 | Draw | multidraw, basevertex | thứ tự gọi host GL = parity mục 8.2.2 |
| 10 | FBO | framebuffer, of_buffer_copier | |
| 11 | Shaderconv | vgpu_shaderconv (1.7k dòng) | corpus diff (mục 5), phần nặng nhất |
| 12 | GL core | main.c overrides | |
| 13 | Program | shader_wrapper | thêm shader cache ở phase tối ưu, không ở đây |
| 14 | Entry | proc.c bảng resolve → Rust; proc_init C giữ, gọi Rust init | version script kiểm symbol |
| 15 | Đổi tên | librustltw.so output, applicationId/package/metadata/README/workflow | commit riêng, theo mục 0 |

Phase 11 có thể tách thành 3 commit con (tokenizer/replace, function-rename, converter
chính). Không đảo thứ tự: module sau phụ thuộc API module trước đã port.

## 4. Corpus shader test (trả lời câu hỏi 4)

Vị trí: `ltw/src/main/rust/testdata/shader-corpus/` (không commit shaderpack bản quyền —
chỉ commit output đã chuyển đổi + script tải/tách).

Nguồn tạo corpus:
1. **Vanilla MC**: trích shader builtin từ jar (post-effect shaders của 1.17+:
   `assets/minecraft/shaders/` — ~100 program, giấy phép cho phép redistribute khi ghi nguồn).
2. **Iris/BSL/Complementary/SEUS**: script `tools/corpus/fetch.py` tải shaderpack giấy phép
   mở (BSL, Complementary có license cho phép), tách file `.vsh/.fsh` thành fixture; chạy
   cục bộ, không commit nguyên pack.
3. **Sodium-generated**: Sodium sinh shader runtime — chụp bằng cờ debug của Sodium khi
   chạy, hoặc tái tạo vài sample từ source `ShaderLoader` của Sodium (chunk shader, cloud).
4. **Tự sinh (fuzz)**: generator GLSL nhỏ (Rust test) bóp biến: version header, layout,
   texture2D/texture, uniform tên trùng keyword (`sample`), multi draw buffers — chục mẫu
   nhỏ cho edge case.

Tạo golden output: build libltw Linux bằng CMake trên host; harness C nhỏ
(`tools/corpus/dump_golden.c`) gọi `ConvertShaderVgpu` + `optimize_shader` với cùng tham số
(`glShaderSource` path: type, 460 → shader_version) trên từng fixture, ghi output vào
`testdata/expected/`. Commit fixtures + golden. Test Rust: chuyển cùng input, so normalize
(không so byte tuyệt đối — so token stream để tránh khác biệt whitespace vô nghĩa, nhưng
khi khác token → FAIL).

Số liệu parity phải báo: `N inputs compared, M differences` — không giấu mẫu số.

## 5. Tối ưu (Bước 5) — đo trước, sau sau

### 5.1. Quy trình test thiết bị (không cài song song)

Hai APK cùng `rendererId=opengles3_ltw` có thể xung đột khi cùng cài — KHÔNG giả định
chạy được. Quy trình so sánh hai chiều:

1. Nếu LTW gốc đang cài: chạy scene chuẩn, ghi baseline (mục 5.2).
2. **Gỡ LTW gốc** (Settings → Apps → gỡ plugin LTW gốc).
3. Cài `Rust-LTW-RendererPlugin-release.apk`; mở app plugin 1 lần để launcher quét.
4. Kiểm tra launcher chọn đúng plugin: settings renderer phải hiện mục tên **Rust-LTW**
   (displayName từ metadata); chọn nó. Xác nhận bằng logcat khi vào game:
   `adb logcat | grep -iE 'rustltw|Rust-LTW'` — shim Rust in dòng khởi tạo riêng
   (`Rust-LTW init`), bản C không in dòng này. Nếu settings còn 2 mục trùng tên LTW →
   plugin cũ chưa gỡ sạch.
5. Chạy scene chuẩn, ghi BENCH.md (cột Rust-LTW).
6. So ngược: gỡ Rust-LTW, cài lại LTW gốc, chạy cùng scene → xác nhận cả hai hướng hoạt
   động và số không nhiễu từ plugin còn lại.

RendererId tạm giữ `opengles3_ltw` (hardcode MojoLauncher); switch `opengles3_rustltw`
chỉ khi launcher cập nhật (1 dòng Renderers.java + 1 metadata).

### 5.2. Baseline & quy tắc đo

- **Bắt buộc có baseline bản C trước khi tối ưu.** Phase 0 build bản C hiện tại, commit
  tag `c-baseline` trên commit tương ứng; chủ repo chạy trên thiết bị ARM thật, số liệu
  ghi vào `docs/rust-port/BENCH.md` (template do phase 0 tạo).
- Scene chuẩn: 1 world mới cố định (seed ghi lại), cùng thời điểm trong game, cùng render
  distance; mỗi lần đo ≥ 60s, ghi 3 lần chạy lấy trung vị.
- Chỉ số: FPS (avg/min), frame-time min/avg/max (`LTW_STATS=1`), draw calls, texture
  uploads, ring allocs/waits/fallbacks, RAM (adb dumpsys meminfo), thời gian compile shader
  tổng khi load world (logcat timestamp từ lần gọi glShaderSource đầu đến lần link cuối).
- Bước 5 KHÔNG bắt đầu nếu thiếu baseline. Mỗi tối ưu: bảng trước/sau trong commit;
  không cải thiện đo được → revert.

Backlog (từ ANALYSIS §4, thứ tự kỳ vọng ROI):
1. Cache biên dịch shader: key = hash(source + type + target version) → kết quả
   optimize_shader/patch (LỚN NHẤT — MC recompile lặp).
2. Bỏ malloc trong hot path: arena cho shader_wrapper link patch; hashbrown inline.
3. Batch glMultiDrawElements: 1 CopyBufferSubData thay vì per-draw (giữ parity thứ tự).
4. NEON có kiểm soát cho glformats/conversion (aarch64: portable SIMD;
   `#[cfg(target_arch = "aarch64")]`).
5. Profile-guided: sau khi có số, cân nhắc `-Cprofile-use` — chỉ nếu đo được.

## 6. Xác minh mỗi phase

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (host).
- Diff-test corpus (host): `cargo test -p ltw --features differential` chạy oracle.
- Android build: `cargo ndk` + `./gradlew :ltw:assembleRelease :renderer-plugin:assembleRelease`.
- ABI check: `nm -D`/`readelf --dyn-syms` so symbol export trước/sau từng phase (script
  `tools/abi_check.sh`, diff với baseline đã commit ở phase 0).
- CI thêm job `rust` (fmt/clippy/test + cargo-ndk build) song song job gradle hiện có;
  không sửa workflow build APK ngoài thêm cache rust + build step cargo (phase 15 mới đổi
  tên artifact nếu cần).

## 7. Rủi ro & mở

- Không cài song song (mục 5.1): mọi so sánh qua quy trình gỡ/cài hai chiều.
- armv7: NEON intrinsics Rust aarch32 **unstable trên stable** (probe 4d1bba7, không phụ
  thuộc diff-test bit) → giữ module pixel ở C cho armv7 qua cfg (C giữ `-mfpu=neon` như cũ).
  32-bit không test được trên host — QEMU user-mode nếu cần.
- glsl_optimizer FFI: một wrapper duy nhất sở hữu vòng đời chuỗi — C cấp phát, Rust chỉ
  đọc; giải phóng qua cùng allocator C qua hàm `optimizer_free` wrapper (test ở phase 11).
  Rust không free chuỗi C bằng allocator Rust, và ngược lại.
- Không test trên thiết bị thật trong sandbox: tích hợp launch-side do chủ repo chạy.

## 8. Điều kiện dừng/hỏi

- Mọi điểm parity mơ hồ (thứ tự call, giá trị trả về biên) → hỏi, không đoán.
- Cần sửa file ngoài `ltw/src/main/rust`, `ltw/src/main/tinywrapper`, `renderer-plugin`,
  CI, docs → hỏi trước.
