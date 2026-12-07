# LTW → Rust: Phân tích codebase

Repo: fork `DuyunDz234/LTW-Recode` của MojoLauncher/LTW (nguồn gốc artDev LTW, LGPL-3.0).
Nhánh làm việc: `rust-ltw` (từ `vibe/optimize-renderer-bccd4f`). Tài liệu này là Bước 1;
không có code Rust nào được viết trước khi duyệt.

---

## 1. LTW là gì

`libltw.so` là **thư viện C thuần** giả danh EGL/GL: nó `dlopen` EGL của hệ thống, chặn
`eglGetProcAddress`, và trả về con trỏ hàm **wrapper gl\*** của chính nó thay vì hàm driver.
Ứng dụng (Minecraft qua LWJGL) giải mọi hàm GL qua LTW → LTW dịch OpenGL core/desktop
(3.3–4.6 bề ngoài) thành OpenGL ES 3.x thật của driver Adreno/Mali.

**Không có Vulkan trong codebase** (grep toàn repo: 0 hit ngoài NIR/Mesa comment).
Luồng render là **GL core → GLES**, không phải GL → GLES/Vulkan.

**Không có JNI do người dùng viết** trong wrapper. Toàn bộ ranh giới Java↔native là:

- `dlopen`/`dlsym` từ phía launcher (MojoLauncher nạp `libltw.so` như một renderer plugin,
  gọi `eglGetProcAddress`/`glXGetProcAddress` do LTW export).
- `renderer-plugin` APK chỉ chứa manifest metadata (`fclPlugin_V2` JSON) + 1 Activity hiển thị
  tên; không gọi native. `wrapper` module là demo APK, cũng không gọi native.

## 2. Sơ đồ module (tất cả C, biên dịch thành `libltw.so` duy nhất)

```
launcher (MojoLauncher/FCL, Java)                     [Ngoài repo]
   │  System.load("libltw.so")  →  __attribute__((constructor)) proc_init()
   ▼
┌────────────────────────── libltw.so ──────────────────────────┐
│ proc.c        eglGetProcAddress/glXGetProcAddress + init     │  ← ABI entry
│   ├ egl.c     eglCreateContext/MakeCurrent/SwapBuffers;      │
│   │           context_t, current_context (thread_local), maps │
│   ├ es3_functions.h/.c  bảng con trỏ hàm host (es3_functions) │
│   └ stubs.c + stubdefs.h  stub no-op cho hàm không hỗ trợ     │
│                                                               │
│ Lớp override GL (được proc.c trả về cho app):                 │
│   main.c          glClearDepth, glMapBuffer, glGetTexLevel*,  │
│                   glTexImage*, texture helpers, glGetString…  │
│   shader_wrapper.c  glCreateShader/Program, glShaderSource,   │
│                   glLinkProgram (patch fragDataLocation),     │
│                   glGetUniformLocation (tên ltw_*)            │
│   multidraw.c     glMultiDraw* (gộp index qua stream ring)    │
│   basevertex.c    glDrawElementsBaseVertex / indirect emu     │
│   framebuffer.c   FBO mapping/attachment                      │
│   of_buffer_copier.c  copy framebuffer qua texture temp       │
│   query.c         fake timer query                            │
│   blending.c      glBlendFunc mapping                         │
│                                                               │
│ Lớp hạ tầng:                                                  │
│   glformats.c     chọn internalformat + convert pixel         │
│                   (ARM NEON khi __aarch64__/__arm__)          │
│   conversion.h    union màu, byte-swap, 565/5551/4444/8888…   │
│   unpack.c        GL_UNPACK_* state shadow + apply            │
│   texcache.c      cache texture desc (depth/format) per level │
│   streamring.c    ring buffer persistent cho upload (fences)  │
│   unordered_map/  hash map int→ptr tự viết                    │
│   stats.c         đếm FPS/draw/upload (atomic), env switch    │
│   env.c, string_utils.c, license_notice.c                     │
│                                                               │
│ Lớp shader pipeline:                                          │
│   vgpu_shaderconv/shaderconv.c  (1.7k dòng C, text rewrite    │
│                   GLSL desktop → ESSL)                        │
│   glsl_optimizer/  (48 MB vendor Mesa glsl_optimizer:         │
│                   C++ nặng, lexer/parser/IR/Mesa IR → GLSL)   │
│                   entry: c_wrapper.cpp::optimize_shader()     │
└───────────────────────────────────────────────────────────────┘
   │ dlopen/dlsym: libEGL.so (hoặc LIBGL_EGL)
   ▼
Driver GLES 3.x (Adreno/Mali/ANGLE)
```

### Phân loại C/C++ vs Java/Kotlin

| Thành phần | Ngôn ngữ | Ghi chú |
|---|---|---|
| toàn bộ tinywrapper (~8k dòng .c/.h) | C99/C11 | ứng viên port Rust |
| unordered_map | C | ~500 dòng |
| vgpu_shaderconv | C | 1729 dòng, string processing thuần |
| glsl_optimizer | **C++** (vendor Mesa) | 48 MB, KHÔNG port tay |
| renderer-plugin, wrapper | Java (2 Activity trivial) | không cần port |
| build | CMake + Gradle/NDK | đổi sang cargo-ndk hỗn hợp |

## 3. Luồng render

1. Launcher `dlopen libltw.so` → `proc_init()` (constructor): dlopen host EGL theo
   `LIBGL_EGL`, lấy `eglGetProcAddress`, nạp toàn bộ bảng `es3_functions` (es3_functions.h
   bắt buộc đủ, thiếu → abort; es3_extended.h tuỳ chọn).
2. App gọi `eglGetProcAddress("glXxx")` → `proc.c` tra `es3_overrides.h` (hàm LTW override),
   rồi `stubdefs.h` (stub), rồi fallback `host_eglGetProcAddress`.
3. `eglMakeCurrent` → tạo `context_t` (maps: shader, program, framebuffer, texdesc,
   texbind; stream rings; es31/shader_version flags).
4. Mỗi frame: app gọi hàm GL qua con trỏ LTW; các hàm override dịch tham số
   (format/depth/unpack/basevertex/multidraw) rồi gọi xuống `es3_functions`.
5. `eglSwapBuffers` → chạy ring fences, glerror watch, stats frame.

## 4. Điểm nóng hiệu năng (thứ tự đo được/nghi ngờ)

1. **glformats.c + conversion.h**: convert pixel dữ liệu upload/readback, NEON hiện chỉ
   bật cho armv7 (`-mfpu=neon`), aarch64 dùng intrinsic rải rác → chỗ tốt nhất cho SIMD/NEON
   có kiểm soát.
2. **shaderconv + optimize_shader**: chuyển dịch GLSL mỗi lần `glShaderSource`; không có
   cache kết quả theo hash source (MC recompile shader lặp lại khi đổi program).
   → cache compile theo (source hash, type) là lợi thế lớn nhất của Rust port.
3. **glMultiDrawElements**: loop CopyBufferSubData per draw; đã có stream ring nhưng
   vẫn 1 copy/draw; có thể batch.
4. **unordered_map**: open-addressing tự viết, OK nhưng alloc per node; Rust hashbrown +
   arena sẽ bỏ malloc trong hot path.
5. **shader_wrapper.glLinkProgram**: malloc/memcpy source mỗi link; patch string qua
   `gl4es_inplace_replace_simple` (realloc nhiều lần).
6. **texcache/texbind maps**: tra cứu per-texture-call; hash map hiện tại dùng key enum.

## 5. Ranh giới FFI/ABI (rất hẹp — thuận lợi cho port)

- **Export duy nhất quan trọng**: mọi symbol `gl*` và `egl*` (version.script
  `global: gl*; egl*; local: *;`). MojoLauncher/LWJGL nạp .so và resolve qua
  `eglGetProcAddress` + `glXGetProcAddress` (export trực tiếp để LWJGL thấy).
- **Constructor**: `proc_init()` chạy khi load; Rust thay bằng `#[ctor]`/link-section
  hoặc giữ shim C nhỏ.
- **Biến toàn cục**: `es3_functions` (bảng con trỏ hàm), `current_context` (thread_local),
  `host_eglGetProcAddress`.
- Không struct nào truyền qua biên giới ra ngoài library. FFI nội bộ giữa các module C —
  port từng module không cần đổi ABI bên ngoài.

## 6. unsafe / UB hiện có (cần chú ý khi port)

- `shader_wrapper.c:150`: `GLchar log[logSize];` — **VLA** từ giá trị driver trả về; nếu
  logSize <= 0 → UB stack overflow.
- `proc.c` ép kiểu con trỏ hàm tự do (enum→ptr maps key), `unordered_map` cast void*↔GLuint.
- `main.c glMapBuffer`: `access` không khớp case nào → `access_range` chưa khởi tạo (UB).
- `glShaderSource`: `SRC_LEN` macro thiếu ngoặc + sai logic (`length != NULL ? …` tính mỗi i),
  nhưng hành vi thực tế là copy full string — phải giữ hành vi đúng, không giữ macro lỗi.
- Conversion union packed — aliasing có chủ đích; Rust làm bằng `u32::from_le_bytes` an toàn.
- `streamring`/`texcache` không có lock; chỉ an toàn vì GL single-thread-per-context;
  Rust phải giữ contract này (không thêm `Mutex` vào hot path).

## 7. Chiến lược đề xuất (tóm tắt, chi tiết ở PLAN.md)

- **End state = B (Rust core + binding perman)** theo port-to-rust: `libltw.so` vẫn là sản
  phẩm, export cùng symbol set. Không xóa FFI.
- Kiến trúc: crate `ltw-core` (cdylib) + **shim C mỏng** giữ `proc.c`/constructor và bảng
  export, gọi vào Rust qua `extern "C"`. Cho phép build hỗn hợp từng commit.
- glsl_optimizer (C++/Mesa) **không port** — link lại như hiện tại, gọi từ Rust qua FFI;
  vgpu_shaderconv (thuần text) port được với test vi sai mạnh.
- Thứ tự port lá→lõi: env, string_utils, unordered_map (thay hashbrown), texcache,
  stats, glformats/conversion (NEON), unpack, blending, query, multidraw, basevertex,
  streamring, of_buffer_copier, framebuffer, main, shader_wrapper, proc/shim.
- Toolchain: cargo-ndk, `crate-type = ["cdylib", "rlib"]`, target `aarch64-linux-android`
  (armv7 vẫn build được vì launcher build cả 4 ABI — quyết định ở PLAN).

---

## 8. PARITY CONTRACT

### 8.1 Đơn vị parity

`libltw.so` khi được MojoLauncher nạp: cùng symbol export, cùng hành vi quan sát được của
app Minecraft (pixel ra framebuffer, câu trả lời của glGet*, log/printf chẩn đoán).

### 8.2 Bắt buộc giữ nguyên (không được sai)

1. **Symbol/ABI**: export `gl*`, `egl*` theo version.script; `glXGetProcAddress` và
   `eglGetProcAddress` giữ ngữ nghĩa trả con trỏ hàm; `proc_init` chạy lúc load (constructor).
2. **Thứ tự gọi host GL**: mọi chuỗi lệnh GLES mà app nhìn thấy phải giống bản C
   (vd. glMultiDrawElements phải rebind GL_ELEMENT_ARRAY_BUFFER về giá trị cũ nếu có VBO).
3. **Định dạng shader đầu ra**: kết quả `optimize_shader` + patch fragout phải byte-identical
   hoặc chấp nhận được bởi cùng driver (test vi sai với corpus shader thật).
4. **glGetString**: version string, extension list, enum trả về không đổi (app/LWJGL branch theo đây).
5. **Env variables**: toàn bộ `LIBGL_*`, `LTW_*` kể tên trong README giữ nguyên tên, mặc định,
   giá trị '1' = bật.
6. **Hành vi lỗi**: trả 0/GL_FALSE/-1 như cũ; không panic ra ngoài FFI (catch_unwind ở shim).
7. **Thread model**: một context một thread như hiện tại; không đổi thành multi-thread.
8. **Metadata plugin**: `fclPlugin_V2` JSON, `rendererId=opengles3_ltw`, đường dẫn `libltw.so`
   phải hoạt động sau đổi tên (hoặc đổi có chủ đích và ghi ở mục 8.4).

### 8.3 Chênh lệch chấp nhận được

- Nội bộ allocator/hash map (không quan sát được).
- Log thêm của Rust (không xóa log cũ có app phụ thuộc? không có bằng chứng → giữ format printf cũ).
- Hiệu năng tốt hơn (đó là mục tiêu).

### 8.4 Chênh lệch có chủ đích (cần duyệt)

- Đổi tên plugin/displayName thành "Rust-LTW" (Bước 3) — giữ `rendererId=opengles3_ltw`
  trừ khi người dùng duyệt đổi (đổi rendererId làm launcher cũ mất cấu hình đã lưu).
- Tên file `.so`: giữ `libltw.so` (metadata plugin tham chiếu cứng) trừ khi người dùng
  đồng ý đổi cả metadata.

### 8.5 Cách đo parity

- Test vi sai unit: glformats/conversion (bảng vector input→output so với C), shaderconv
  (corpus), string_utils, unordered_map (stress so khớp).
- Test ABI: `nm -D libltw.so` so symbol set C vs Rust shim; `readelf` kiểm version script.
- Tích hợp: build AAR/plugin APK, cài lên launcher thật, chạy MC cùng scene (Bước 5).

### 8.6 Không port

- glsl_optimizer (C++/Mesa vendor) — link lại nguyên trạng.
- renderer-plugin Java Activity, wrapper demo APK — giữ nguyên (chỉ đổi tên ở Bước 3).
