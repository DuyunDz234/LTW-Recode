use crate::app::{Action, App, Tab, TAB_COUNT};
use crate::draw::Rect;
use crate::theme::*;

pub const HEADER_H: i32 = 56;
pub const NAV_H: i32 = 58;

pub fn fmt_count(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.2}M", v as f64 / 1_000_000.0)
    } else if v >= 1_000 {
        format!("{:.1}K", v as f64 / 1_000.0)
    } else {
        format!("{}", v)
    }
}

pub fn fmt_bytes(v: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut val = v as f64;
    let mut u = 0;
    while val >= 1024.0 && u < units.len() - 1 {
        val /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{} {}", v, units[0])
    } else {
        format!("{:.1} {}", val, units[u])
    }
}

pub fn fmt_us(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.2} s", v as f64 / 1_000_000.0)
    } else if v >= 1_000 {
        format!("{:.1} ms", v as f64 / 1_000.0)
    } else {
        format!("{} \u{00b5}s", v)
    }
}

fn fps_color(fps: f64) -> Color {
    if fps >= 55.0 {
        GREEN
    } else if fps >= 30.0 {
        WARN
    } else {
        ERR
    }
}

fn draw_card(app: &mut App, r: Rect, fill: Color) {
    let s = app.scale;
    app.surface.round_rect(r, RADIUS * s, STROKE);
    app.surface.round_rect(r.inset(1), RADIUS * s - 1.0, fill);
}

fn draw_label(app: &mut App, x: f32, y: f32, s: &str, px: f32, bold: bool, color: Color) {
    app.text.draw_top_left(&mut app.surface, x, y, s, px, bold, color);
}

pub fn draw_screen(app: &mut App) {
    let w = app.surface.w;
    let h = app.surface.h;
    let top = app.inset_top;
    let bottom = app.inset_bottom;
    draw_header(app);
    let header_px = app.dp(HEADER_H);
    let nav_px = app.dp(NAV_H);
    let content_top = top + header_px;
    let content = Rect::new(
        0,
        content_top,
        w,
        (h - top - header_px - nav_px - bottom).max(1),
    );
    app.surface.push_clip(content);
    match app.tab {
        Tab::Overview => draw_overview(app),
        Tab::Chart => draw_chart(app),
        Tab::Bottleneck => draw_bottleneck(app),
        Tab::Config => draw_config(app),
        Tab::Log => draw_log(app),
    }
    app.surface.pop_clip();
    draw_nav(app);
    app.surface.fill_rect(0, h - bottom - nav_px, w, 1, STROKE_SOFT);
}

fn status_text(app: &App) -> (&'static str, Color) {
    if app.demo {
        ("Chế độ demo", PURPLE)
    } else if !app.has_access {
        ("Cần quyền lưu trữ", WARN)
    } else if app.telemetry.is_some() {
        ("Đang theo dõi", GREEN)
    } else {
        ("Chưa có dữ liệu", TEXT_DIM)
    }
}

fn draw_header(app: &mut App) {
    let w = app.surface.w;
    let top = app.inset_top;
    let header_px = app.dp(HEADER_H);
    app.surface.fill_rect(0, top, w, header_px, BG0);
    app.surface.fill_rect(0, top + header_px - 1, w, 1, STROKE_SOFT);
    let pad = app.dp(MARGIN);
    let title_px = app.dpf(17.0);
    let sub_px = app.dpf(11.5);
    let title_h = app.text.line_height(title_px, true);
    let sub_h = app.text.line_height(sub_px, false);
    let text_block = title_h + sub_h + app.dpf(3.0);
    let baseline_y = top as f32 + (header_px as f32 - text_block) / 2.0;
    draw_label(app, pad as f32, baseline_y, "LTW Renderer", title_px, true, TEXT);
    let (st, stc) = status_text(app);
    let dot_r = app.dpf(3.0);
    let dot_cy = baseline_y + title_h + sub_h / 2.0;
    app.surface.fill_circle(pad as f32 + dot_r, dot_cy, dot_r, stc);
    draw_label(
        app,
        (pad + app.dp(8)) as f32,
        baseline_y + title_h + app.dpf(3.0),
        st,
        sub_px,
        false,
        stc,
    );

    let chip_px = app.dpf(12.0);
    let chip_h = app.dpf(30.0);
    let mut chip_w = app.text.measure("Demo", chip_px, true) + app.dpf(24.0);
    let mut chip_x = w - pad - chip_w as i32;
    let chip_y = top + (header_px as i32 - chip_h as i32) / 2;
    let demo_rect = Rect::new(chip_x, chip_y, chip_w as i32, chip_h as i32);
    if app.demo {
        app.surface.round_rect(demo_rect, chip_h / 2.0, PURPLE);
    } else {
        app.surface.round_rect(demo_rect, chip_h / 2.0, BG2);
    }
    let tw = app.text.measure("Demo", chip_px, true);
    let demo_lh = app.text.line_height(chip_px, true);
    app.text.draw_top_left(
        &mut app.surface,
        chip_x as f32 + (chip_w - tw) / 2.0,
        chip_y as f32 + (chip_h - demo_lh) / 2.0,
        "Demo",
        chip_px,
        true,
        if app.demo { BG0 } else { TEXT_DIM },
    );
    app.register(demo_rect, Action::ToggleDemo);

    if !app.has_access && !app.demo {
        chip_w = app.text.measure("Cấp quyền", chip_px, true) + app.dpf(24.0);
        chip_x -= chip_w as i32 + app.dp(8);
        let perm_rect = Rect::new(chip_x, chip_y, chip_w as i32, chip_h as i32);
        app.surface.round_rect(perm_rect, chip_h / 2.0, ACCENT);
        let tw = app.text.measure("Cấp quyền", chip_px, true);
        let perm_lh = app.text.line_height(chip_px, true);
        app.text.draw_top_left(
            &mut app.surface,
            chip_x as f32 + (chip_w - tw) / 2.0,
            chip_y as f32 + (chip_h - perm_lh) / 2.0,
            "Cấp quyền",
            chip_px,
            true,
            Color::rgb(255, 255, 255),
        );
        app.register(perm_rect, Action::RequestPermission);
    }
}

fn draw_nav(app: &mut App) {
    let w = app.surface.w;
    let h = app.surface.h;
    let nav_px = app.dp(NAV_H);
    let y0 = h - app.inset_bottom - nav_px;
    app.surface.fill_rect(0, y0 + 1, w, nav_px - 1, BG0);
    let item_w = w as f32 / TAB_COUNT as f32;
    let label_px = app.dpf(10.0);
    let _label_h = app.text.line_height(label_px, false);
    for i in 0..TAB_COUNT {
        let tab = Tab::from_index(i);
        let active = app.tab.index() == i;
        let color = if active { ACCENT } else { TEXT_FAINT };
        let cx = item_w * i as f32 + item_w / 2.0;
        let icon_cy = y0 as f32 + app.dpf(18.0);
        draw_nav_icon(app, cx, icon_cy, tab, color);
        let tw = app.text.measure(tab.label(), label_px, active);
        let ly = icon_cy + app.dpf(14.0);
        app.text.draw_top_left(
            &mut app.surface,
            cx - tw / 2.0,
            ly,
            tab.label(),
            label_px,
            active,
            color,
        );
        let hit = Rect::new((item_w * i as f32) as i32, y0, item_w as i32, nav_px);
        app.register(hit, Action::Tab(i));
    }
}

fn draw_nav_icon(app: &mut App, cx: f32, cy: f32, tab: Tab, color: Color) {
    let s = app.scale;
    match tab {
        Tab::Overview => {
            app.surface.ring_arc(cx, cy, 9.0 * s, 3.0 * s, 135f32.to_radians(), 270f32.to_radians(), color);
            app.surface.fill_circle(cx + 2.0 * s, cy + 2.0 * s, 2.2 * s, color);
        }
        Tab::Chart => {
            for (i, bar_h) in [7.0f32, 13.0, 10.0].iter().enumerate() {
                let bx = cx + (i as f32 - 1.0) * 6.5 * s - 2.0 * s;
                app.surface.round_rect(
                    Rect::new(bx as i32, (cy + 8.0 * s - bar_h * s) as i32, (4.0 * s) as i32, (bar_h * s) as i32),
                    2.0 * s,
                    color,
                );
            }
        }
        Tab::Bottleneck => {
            let r = 11.0 * s;
            app.surface.line(cx, cy - r * 0.8, cx - r, cy + r * 0.7, 2.6 * s, color);
            app.surface.line(cx, cy - r * 0.8, cx + r, cy + r * 0.7, 2.6 * s, color);
            app.surface.line(cx - r, cy + r * 0.7, cx + r, cy + r * 0.7, 2.6 * s, color);
            app.surface.fill_circle(cx, cy + r * 0.15, 1.6 * s, color);
            app.surface.fill_rect((cx - 1.0 * s) as i32, (cy - r * 0.35) as i32, (2.0 * s) as i32, (5.0 * s) as i32, color);
        }
        Tab::Config => {
            for (i, kx) in [0.35f32, 0.65, 0.45].iter().enumerate() {
                let ly = cy + (i as f32 - 1.0) * 8.0 * s;
                app.surface.fill_rect(
                    (cx - 11.0 * s) as i32,
                    (ly - 1.1 * s) as i32,
                    (22.0 * s) as i32,
                    (2.2 * s) as i32,
                    color,
                );
                let kx = cx + (*kx - 0.5) * 22.0 * s;
                app.surface.fill_circle(kx, ly, 3.4 * s, color);
            }
        }
        Tab::Log => {
            app.surface.round_rect(
                Rect::new((cx - 8.0 * s) as i32, (cy - 10.0 * s) as i32, (16.0 * s) as i32, (20.0 * s) as i32),
                3.0 * s,
                color,
            );
            app.surface.round_rect(
                Rect::new((cx - 5.5 * s) as i32, (cy - 5.5 * s) as i32, (11.0 * s) as i32, (2.0 * s) as i32),
                1.0 * s,
                BG0,
            );
            app.surface.round_rect(
                Rect::new((cx - 5.5 * s) as i32, (cy - 0.5 * s) as i32, (11.0 * s) as i32, (2.0 * s) as i32),
                1.0 * s,
                BG0,
            );
            app.surface.round_rect(
                Rect::new((cx - 5.5 * s) as i32, (cy + 4.5 * s) as i32, (7.0 * s) as i32, (2.0 * s) as i32),
                1.0 * s,
                BG0,
            );
        }
    }
}

struct Cursor {
    x: f32,
    y: f32,
    w: f32,
    margin: f32,
    gap: f32,
}

impl Cursor {
    fn card_start(app: &App) -> Cursor {
        Cursor {
            x: app.dp(MARGIN) as f32,
            y: app.content_top() + app.dpf(8.0) - app.scroll[app.tab.index()],
            w: (app.surface.w - 2 * app.dp(MARGIN)) as f32,
            margin: app.dp(MARGIN) as f32,
            gap: app.dp(CARD_GAP) as f32,
        }
    }
    fn advance(&mut self, dy: f32) {
        self.y += dy;
    }
    fn next_card_y(&mut self) {
        self.y += self.gap;
    }
}

fn section_title(app: &mut App, c: &mut Cursor, title: &str) {
    let px = app.dpf(12.5);
    let h = app.text.line_height(px, true);
    draw_label(app, c.x, c.y, title, px, true, TEXT_DIM);
    c.advance(h + app.dpf(6.0));
}

fn counter_row(app: &mut App, c: &mut Cursor, label: &str, value: &str, color: Color) {
    let px = app.dpf(13.0);
    let h = app.text.line_height(px, false);
    draw_label(app, c.x + app.dpf(CARD_PADDING) as f32, c.y, label, px, false, TEXT_DIM);
    let vw = app.text.measure(value, px, true);
    draw_label(
        app,
        c.x + c.w - app.dpf(CARD_PADDING) as f32 - vw,
        c.y,
        value,
        px,
        true,
        color,
    );
    c.advance(h + app.dpf(8.0));
}

fn empty_state(app: &mut App, c: &mut Cursor, title: &str, body: &str, need_perm: bool) {
    let pad = app.dpf(CARD_PADDING);
    let body_px = app.dpf(13.0);
    let lines = app.text.wrap(body, c.w - 2.0 * pad as f32, body_px, false);
    let title_px = app.dpf(16.0);
    let line_h = app.text.line_height(body_px, false);
    let mut card_h = app.dpf(24.0) + app.text.line_height(title_px, true) + app.dpf(8.0)
        + (lines.len() as f32) * (app.dpf(4.0) + line_h) + pad * 2.0;
    if need_perm {
        card_h += app.dpf(52.0);
    }
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, card_h as i32);
    draw_card(app, r, BG1);
    let mut ty = c.y + pad;
    draw_label(app, c.x + pad, ty, title, title_px, true, WARN);
    ty += app.text.line_height(title_px, true) + app.dpf(8.0);
    for l in &lines {
        draw_label(app, c.x + pad, ty, l, body_px, false, TEXT_DIM);
        ty += line_h + app.dpf(4.0);
    }
    if need_perm {
        let btn_h = app.dp(44);
        let btn_y = c.y as i32 + card_h as i32 - app.dp(12) - btn_h;
        let btn_w = (c.w as i32 - 2 * app.dp(24)).max(1);
        let btn = Rect::new(c.x as i32 + app.dp(24), btn_y, btn_w, btn_h);
        app.surface.round_rect(btn, RADIUS_SMALL * app.scale, ACCENT);
        let label = "Cấp quyền lưu trữ";
        let bpx = app.dpf(14.0);
        let tw = app.text.measure(label, bpx, true);
        let btn_lh = app.text.line_height(bpx, true);
        app.text.draw_top_left(
            &mut app.surface,
            btn.x as f32 + (btn.w as f32 - tw) / 2.0,
            btn.y as f32 + (btn_h as f32 - btn_lh) / 2.0,
            label,
            bpx,
            true,
            Color::rgb(255, 255, 255),
        );
        app.register(btn, Action::RequestPermission);
    }
    c.y += card_h;
    c.next_card_y();
}

fn draw_overview(app: &mut App) {
    let mut c = Cursor::card_start(app);
    let has_data = app.telemetry.is_some();
    if !has_data {
        let (title, body) = if app.demo {
            ("Không có dữ liệu thật", "Đang hiển thị dữ liệu demo. Tắt chế độ Demo ở góc trên để xem dữ liệu thật từ thư mục LTW.")
        } else if !app.has_access {
            ("Cần quyền lưu trữ", "Ứng dụng cần quyền đọc bộ nhớ dùng chung để đọc telemetry, ltw.conf và nhật ký từ thư mục /storage/emulated/0/LTW.")
        } else {
            ("Chưa có dữ liệu telemetry", "Hãy đảm bảo telemetry=1 trong ltw.conf, khởi động lại game và vào thế giới chơi vài phút. File telemetry-*.json sẽ xuất hiện trong LTW/telemetry.")
        };
        empty_state(app, &mut c, title, body, !app.has_access && !app.demo);
    }
    if let Some(t) = app.telemetry.clone() {
        draw_fps_dial(app, &mut c, &t);
        let mut grid = draw_metric_grid(app, &mut c, &t);
        draw_counters_card(app, &mut grid, &t);
    }
    let idx = app.tab.index();
    app.content_height[idx] = c.y - app.content_top();
}

fn draw_fps_dial(app: &mut App, c: &mut Cursor, t: &crate::data::Telemetry) {
    let card_h = app.dp(210);
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, card_h);
    draw_card(app, r, BG1);
    let cx = c.x + c.w / 2.0;
    let cy = c.y + app.dpf(98.0);
    let radius = app.dpf(64) as f32;
    let thickness = app.dpf(13) as f32;
    let start = 135f32.to_radians();
    let full_sweep = 270f32.to_radians();
    app.surface.ring_arc(cx, cy, radius, thickness, start, full_sweep, BG3);
    let max_fps = 120.0f64;
    let frac = (t.avg_fps / max_fps).clamp(0.0, 1.0);
    let vc = fps_color(t.avg_fps);
    if frac > 0.001 {
        app.surface.ring_arc(cx, cy, radius, thickness, start, full_sweep * frac as f32, vc);
    }
    let fps_px = app.dpf(34.0);
    let fps_txt = format!("{}", t.avg_fps.round() as i64);
    let fw = app.text.measure(&fps_txt, fps_px, true);
    let fps_ascent = app.text.ascent(fps_px, true);
    let fps_top = cy - fps_ascent / 2.0 - app.dpf(2.0);
    app.text.draw_top_left(
        &mut app.surface,
        cx - fw / 2.0,
        fps_top,
        &fps_txt,
        fps_px,
        true,
        TEXT,
    );
    let lbl_px = app.dpf(11.5);
    let lw = app.text.measure("FPS trung bình", lbl_px, false);
    let lbl_top = cy + fps_ascent / 2.0 + app.dpf(6.0);
    app.text.draw_top_left(
        &mut app.surface,
        cx - lw / 2.0,
        lbl_top,
        "FPS trung bình",
        lbl_px,
        false,
        TEXT_DIM,
    );
    let stab_px = app.dpf(12.5);
    let stab_txt = format!("Độ ổn định {:.1}%", t.stability);
    let sw = app.text.measure(&stab_txt, stab_px, true);
    let stab_color = if t.stability >= 85.0 {
        GREEN
    } else if t.stability >= 60.0 {
        WARN
    } else {
        ERR
    };
    let stab_top = c.y + app.dpf(172.0);
    app.text.draw_top_left(
        &mut app.surface,
        cx - sw / 2.0,
        stab_top,
        &stab_txt,
        stab_px,
        true,
        stab_color,
    );
    let bar_y = c.y + app.dpf(192.0);
    let bar_w = c.w - 2.0 * app.dp(CARD_PADDING) as f32;
    let bar = Rect::new(
        (c.x + app.dp(CARD_PADDING) as f32) as i32,
        bar_y as i32,
        bar_w as i32,
        app.dp(6),
    );
    app.surface.round_rect(bar, app.dpf(3) as f32, BG3);
    let fill_w = (bar_w * (t.stability as f32 / 100.0).clamp(0.0, 1.0)) as i32;
    if fill_w > 0 {
        app.surface.round_rect(
            Rect::new(bar.x, bar.y, fill_w, bar.h),
            app.dpf(3) as f32,
            stab_color,
        );
    }
    c.y += card_h as f32;
    c.next_card_y();
}

fn metric_cell(app: &mut App, x: i32, y: i32, w: i32, h: i32, label: &str, value: &str, color: Color) {
    let r = Rect::new(x, y, w, h);
    draw_card(app, r, BG1);
    let pad = app.dp(CARD_PADDING) as f32;
    let lpx = app.dpf(11.5);
    draw_label(app, x as f32 + pad, y as f32 + pad, label, lpx, false, TEXT_DIM);
    let vpx = app.dpf(20.0);
    let va = app.text.ascent(vpx, true);
    draw_label(
        app,
        x as f32 + pad,
        (y + h) as f32 - pad - va - app.dpf(6.0),
        value,
        vpx,
        true,
        color,
    );
}

fn draw_metric_grid(app: &mut App, c: &mut Cursor, t: &crate::data::Telemetry) -> Cursor {
    let gap = app.dp(CARD_GAP);
    let cell_w = ((c.w - gap as f32) / 2.0) as i32;
    let cell_h = app.dp(84);
    metric_cell(
        app,
        c.x as i32,
        c.y as i32,
        cell_w,
        cell_h,
        "FPS P1 (1% thấp)",
        &format!("{:.0}", t.fps_p1),
        fps_color(t.fps_p1),
    );
    metric_cell(
        app,
        c.x as i32 + cell_w + gap,
        c.y as i32,
        cell_w,
        cell_h,
        "FPS P0.1 (0.1% thấp)",
        &format!("{:.0}", t.fps_p01),
        fps_color(t.fps_p01),
    );
    metric_cell(
        app,
        c.x as i32,
        (c.y as i32) + cell_h + gap,
        cell_w,
        cell_h,
        "Jitter",
        &format!("{:.1}%", t.jitter_pct),
        if t.jitter_pct < 10.0 { GREEN } else if t.jitter_pct < 25.0 { WARN } else { ERR },
    );
    metric_cell(
        app,
        c.x as i32 + cell_w + gap,
        (c.y as i32) + cell_h + gap,
        cell_w,
        cell_h,
        "Spikes",
        &format!("{:.1}%", t.spike_pct),
        if t.spike_pct < 2.0 { GREEN } else if t.spike_pct < 8.0 { WARN } else { ERR },
    );
    c.y += (cell_h * 2 + gap) as f32;
    c.next_card_y();
    c.clone_shallow()
}

impl Cursor {
    fn clone_shallow(&self) -> Cursor {
        Cursor {
            x: self.x,
            y: self.y,
            w: self.w,
            margin: self.margin,
            gap: self.gap,
        }
    }
}

fn draw_counters_card(app: &mut App, c: &mut Cursor, t: &crate::data::Telemetry) {
    let pad = app.dpf(CARD_PADDING);
    let title_px = app.dpf(13.5);
    let row_px = app.dpf(13.0);
    let row_h = app.text.line_height(row_px, false) + app.dpf(8.0);
    let rows: Vec<(&str, String, Color)> = vec![
        ("Lệnh vẽ", fmt_count(t.counters.draw_calls), TEXT),
        ("Upload texture", format!("{} lần, {}", fmt_count(t.counters.uploads), fmt_bytes(t.counters.upload_bytes)), TEXT),
        ("Shader biên dịch", format!("{} ({}s)", fmt_count(t.counters.shader_compiles), (t.counters.shader_compile_us / 1_000_000)), TEXT),
        ("Cache texture", format!("{} hit / {} miss", fmt_count(t.counters.texcache_hits), fmt_count(t.counters.texcache_misses)), GREEN),
        ("Drawbuffer đã lưu", fmt_count(t.counters.drawbuffers_saved), GREEN),
        ("Chờ ring buffer", format!("{} lần ({} fallback)", fmt_count(t.counters.ring_waits), fmt_count(t.counters.ring_fallbacks)), if t.counters.ring_waits > 1000 { WARN } else { TEXT }),
        ("Lỗi GL", format!("{}", t.counters.gl_errors), if t.counters.gl_errors == 0 { GREEN } else { ERR }),
        ("Tổng thời gian GPU", fmt_us(t.counters.gpu_us_total), TEXT),
        ("Overhead của LTW", format!("{:.0} ns/khung", t.self_overhead_ns_per_frame), if t.self_overhead_ns_per_frame < 500.0 { GREEN } else { WARN }),
    ];
    let title_h = app.text.line_height(title_px, true);
    let card_h = pad as i32 * 2 + title_h as i32 + app.dp(6) + (rows.len() as i32) * row_h as i32;
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, card_h);
    draw_card(app, r, BG1);
    let mut y = c.y + pad;
    draw_label(app, c.x + pad, y, "Bộ đếm phiên", title_px, true, TEXT);
    y += title_h + app.dpf(6.0);
    for (label, value, color) in &rows {
        counter_row(app, &mut Cursor { x: c.x, y, w: c.w, margin: c.margin, gap: c.gap }, label, value, *color);
        y += row_h;
    }
    c.y += card_h as f32;
    c.next_card_y();
    if let Some(path) = &app.telemetry_path {
        let spx = app.dpf(10.5);
        let short = app.text.ellipsize(path, c.w, spx, false);
        draw_label(app, c.x, c.y, &short, spx, false, TEXT_FAINT);
        let lh = app.text.line_height(spx, false);
        c.advance(lh);
    }
    let interval_px = app.dpf(10.5);
    let info = format!("{} khung / {} ms cập nhật", t.frames, t.interval_ms);
    draw_label(app, c.x, c.y, &info, interval_px, false, TEXT_FAINT);
    c.advance(app.text.line_height(interval_px, false));
}

fn draw_chart(app: &mut App) {
    let mut c = Cursor::card_start(app);
    let t_owned = app.telemetry.clone();
    match &t_owned {
        None => {
            let (title, body) = if !app.has_access {
                ("Cần quyền lưu trữ", "Cấp quyền để xem đồ thị thời gian khung từ telemetry.")
            } else {
                ("Chưa có dữ liệu", "Đồ thị sẽ xuất hiện khi telemetry đang chạy và có file dữ liệu trong LTW/telemetry.")
            };
            empty_state(app, &mut c, title, body, !app.has_access && !app.demo);
            app.content_height[app.tab.index()] = c.y - app.content_top();
            return;
        }
        Some(t) => {
            let frames = &t.recent_frames;
            if frames.is_empty() {
                empty_state(app, &mut c, "Chưa có mẫu khung", "Telemetry chưa ghi lại đủ dữ liệu khung hình.", false);
                app.content_height[app.tab.index()] = c.y - app.content_top();
                return;
            }
            let plot_h = app.dpf(240.0);
            let pad = app.dpf(CARD_PADDING);
            let labels_w = app.dpf(30);
            let card_h = (plot_h + pad * 2.0 + app.dpf(30.0)) as i32;
            let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, card_h);
            draw_card(app, r, BG1);
            let title_px = app.dpf(13.5);
            draw_label(app, c.x + pad, c.y + pad, "Thời gian khung (µs) — 120 khung gần nhất", title_px, true, TEXT);
            let plot_x = c.x + pad + labels_w;
            let plot_w = c.w - 2.0 * pad - labels_w;
            let plot_y = c.y + pad + app.text.line_height(title_px, true) + app.dpf(6.0);
            let plot_r = Rect::new(plot_x as i32, plot_y as i32, plot_w as i32, plot_h as i32);
            app.surface.round_rect(plot_r, app.dpf(6) as f32, BG0);
            let max_us = frames.iter().copied().max().unwrap_or(1).max(1) as f32;
            let scale_y = |v: u32| -> f32 { plot_h * (v as f32 / max_us).clamp(0.0, 1.0) };
            for (guide_us, label) in [(16667f32, "60"), (33333.0, "30")] {
                if guide_us < max_us {
                    let gy = plot_y + plot_h - scale_y(guide_us as u32);
                    app.surface.hline(plot_x as i32, gy as i32, plot_w as i32, STROKE);
                    let gpx = app.dpf(10.0);
                    let gtop = gy - app.dpf(6.0);
                    app.text.draw_top_left(&mut app.surface, c.x + pad, gtop, label, gpx, false, TEXT_FAINT);
                }
            }
            let n = frames.len();
            let bar_w = plot_w / n as f32;
            for (i, &f) in frames.iter().enumerate() {
                let h = scale_y(f).max(1.0);
                let bx = plot_x + i as f32 * bar_w;
                let color = if f <= 16_700 {
                    GREEN
                } else if f <= 33_400 {
                    WARN
                } else {
                    ERR
                };
                app.surface.fill_rect(
                    bx as i32,
                    (plot_y + plot_h - h) as i32,
                    (bar_w.max(1.0)) as i32,
                    h as i32,
                    color,
                );
            }
            let mut sum = 0f64;
            let mut mn = u32::MAX;
            let mut mx = 0u32;
            for &f in frames {
                sum += f as f64;
                mn = mn.min(f);
                mx = mx.max(f);
            }
            let stat_px = app.dpf(11.5);
            let stat = format!("TB {:.0} µs · Thấp nhất {} µs · Cao nhất {} µs", sum / n as f64, mn, mx);
            let stat_top = c.y + card_h as f32 - pad - app.text.line_height(stat_px, false);
            draw_label(app, c.x + pad, stat_top, &stat, stat_px, false, TEXT_DIM);
            c.y += card_h as f32;
            c.next_card_y();

            let cap_px = app.dpf(12.5);
            let lines = app.text.wrap(
                "Cột xanh = đủ 60 FPS (≤16.7 ms). Cột vàng = trên 30 nhưng dưới 60 FPS. Cột đỏ = khung trên 33.4 ms (rơi FPS).",
                c.w,
                cap_px,
                false,
            );
            for l in &lines {
                draw_label(app, c.x, c.y, l, cap_px, false, TEXT_FAINT);
                c.advance(app.text.line_height(cap_px, false) + app.dpf(2.0));
            }
        }
    }
    app.content_height[app.tab.index()] = c.y - app.content_top();
}

fn bottleneck_info(kind: &str) -> (&'static str, &'static str, Color) {
    match kind {
        "cpu-bound" => ("CPU là nút nghẽn", "CPU đang giới hạn tốc độ tạo lệnh vẽ. Thử giảm khoảng cách render, số entity hoặc bật cache draw call của LTW.", WARN),
        "gpu-bound" => ("GPU là nút nghẽn", "GPU chiếm nhiều thời gian nhất mỗi khung. Thử giảm độ phân giải render, tắt bóng đổ hoặc giảm khoảng cách render.", WARN),
        "memory-bound" => ("Bộ nhớ là nút nghẽn", "Băng thông bộ nhớ hoặc upload texture đang là hạn chế. Thử giảm hạt nhân chất liệu và khoảng cách render.", WARN),
        "shader-compile" => ("Đang biên dịch shader", "Nút nghẽn hiện tại là biên dịch shader (thường khi mới vào game). Sẽ giảm dần khi cache shader ấm.", CYAN),
        "mixed" => ("Nút nghẽn hỗn hợp", "CPU và GPU thay nhau là điểm nghẽn. Cân nhắc giảm cả cài đặt CPU lẫn GPU.", WARN),
        _ => ("Chưa xác định", "Chưa đủ dữ liệu để xác định nút nghẽn. Chơi thêm vài phút với telemetry bật.", TEXT_DIM),
    }
}

fn draw_bottleneck(app: &mut App) {
    let mut c = Cursor::card_start(app);
    let t = match &app.telemetry {
        None => {
            let (title, body) = if !app.has_access {
                ("Cần quyền lưu trữ", "Cấp quyền để đọc dữ liệu telemetry và phân tích nút nghẽn.")
            } else {
                ("Chưa có dữ liệu", "Phân tích nút nghẽn cần file telemetry từ phiên chơi game.")
            };
            empty_state(app, &mut c, title, body, !app.has_access && !app.demo);
            app.content_height[app.tab.index()] = c.y - app.content_top();
            return;
        }
        Some(t) => t.clone(),
    };
    let (title, desc, color) = bottleneck_info(&t.bottleneck);
    let pad = app.dpf(CARD_PADDING);
    let title_px = app.dpf(17.0);
    let desc_px = app.dpf(13.0);
    let desc_lines = app.text.wrap(desc, c.w - 2.0 * pad, desc_px, false);
    let desc_h = desc_lines.len() as f32 * (app.text.line_height(desc_px, false) + app.dpf(3.0));
    let badge_h = app.dpf(26.0);
    let card_h = (pad * 2.0 + badge_h + app.dpf(10.0) + app.text.line_height(title_px, true) + app.dpf(6.0) + desc_h) as i32;
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, card_h);
    draw_card(app, r, BG1);
    let badge = Rect::new((c.x + pad) as i32, (c.y + pad) as i32, app.dp(72), badge_h as i32);
    app.surface.round_rect(badge, badge_h as f32 / 2.0, color.with_alpha(38));
    let bpx = app.dpf(10.5);
    let bw = app.text.measure(&t.bottleneck.to_uppercase(), bpx, true);
    let badge_lh = app.text.line_height(bpx, true);
    app.text.draw_top_left(
        &mut app.surface,
        badge.x as f32 + (badge.w as f32 - bw) / 2.0,
        badge.y as f32 + (badge_h - badge_lh) / 2.0,
        &t.bottleneck.to_uppercase(),
        bpx,
        true,
        color,
    );
    let mut y = c.y + pad + badge_h as f32 + app.dpf(10.0);
    draw_label(app, c.x + pad, y, title, title_px, true, TEXT);
    y += app.text.line_height(title_px, true) + app.dpf(6.0);
    for l in &desc_lines {
        draw_label(app, c.x + pad, y, l, desc_px, false, TEXT_DIM);
        y += app.text.line_height(desc_px, false) + app.dpf(3.0);
    }
    c.y += card_h as f32;
    c.next_card_y();

    section_title(app, &mut c, "Khung đơ (stall) theo mức độ");
    let stall_card_h = app.dp(158);
    let stall_card = Rect::new(c.x as i32, c.y as i32, c.w as i32, stall_card_h);
    draw_card(app, stall_card, BG1);
    let mut y = c.y + pad;
    let stall_label_px = app.dpf(12.5);
    let stall_row_h = app.dpf(27.0);
    let stall_rows: [(&str, u32, Color); 4] = [
        ("≥ 100 ms", t.stalls.ge100, WARN),
        ("≥ 250 ms", t.stalls.ge250, WARN),
        ("≥ 500 ms", t.stalls.ge500, ERR),
        ("≥ 1 giây", t.stalls.ge1000, ERR),
    ];
    for (label, count, color) in &stall_rows {
        draw_label(app, c.x + pad, y, label, stall_label_px, false, TEXT_DIM);
        let text = format!("{} lần", count);
        let tw = app.text.measure(&text, stall_label_px, true);
        let ccol = if *count > 0 { *color } else { TEXT_FAINT };
        draw_label(app, c.x + c.w - pad - tw, y, &text, stall_label_px, true, ccol);
        y += stall_row_h;
    }
    c.y += stall_card_h as f32;
    c.next_card_y();

    section_title(app, &mut c, "Chi tiết bộ đếm");
    let bar_card = Rect::new(c.x as i32, c.y as i32, c.w as i32, app.dp(238));
    draw_card(app, bar_card, BG1);
    let mut y = c.y + pad;
    let per_frame = |v: u64| -> f32 { v as f32 / t.frames.max(1) as f32 };
    let hit_rate = if t.counters.texcache_hits + t.counters.texcache_misses > 0 {
        t.counters.texcache_hits as f32 / (t.counters.texcache_hits + t.counters.texcache_misses) as f32 * 100.0
    } else {
        0.0
    };
    let rows: Vec<(&str, f32, String)> = vec![
        ("Lệnh vẽ / khung", per_frame(t.counters.draw_calls).min(1000.0) / 10.0, format!("{:.0}", per_frame(t.counters.draw_calls))),
        ("Upload / khung", per_frame(t.counters.uploads).min(100.0), format!("{:.1}", per_frame(t.counters.uploads))),
        ("Cache texture hit", hit_rate, String::new()),
        ("Chờ ring / khung", per_frame(t.counters.ring_waits).min(100.0), format!("{:.2}", per_frame(t.counters.ring_waits))),
        ("Spike khung", t.spike_pct as f32, format!("{:.1}%", t.spike_pct)),
        ("Jitter", t.jitter_pct as f32, format!("{:.1}%", t.jitter_pct)),
    ];
    let label_px = app.dpf(12.0);
    let bar_h = app.dp(6);
    let row_h = app.text.line_height(label_px, false) + bar_h as f32 + app.dpf(14.0);
    let bar_w = c.w - 2.0 * pad;
    for (label, pct, extra) in &rows {
        let p = pct.clamp(0.0, 100.0) / 100.0;
        let text = if extra.is_empty() {
            format!("{:.1}%", pct)
        } else {
            extra.clone()
        };
        draw_label(app, c.x + pad, y, label, label_px, false, TEXT_DIM);
        let tw = app.text.measure(&text, label_px, true);
        draw_label(app, c.x + c.w - pad - tw, y, &text, label_px, true, TEXT);
        let by = y + app.text.line_height(label_px, false) + app.dpf(4.0);
        let track = Rect::new((c.x + pad) as i32, by as i32, bar_w as i32, bar_h);
        app.surface.round_rect(track, bar_h as f32 / 2.0, BG3);
        let fill_w = (bar_w * p as f32) as i32;
        if fill_w > 0 {
            let bc = if p > 0.75 { ERR } else if p > 0.45 { WARN } else { GREEN };
            app.surface.round_rect(Rect::new(track.x, track.y, fill_w, bar_h), bar_h as f32 / 2.0, bc);
        }
        y += row_h;
    }
    c.y += app.dp(238) as f32;
    c.next_card_y();
    app.content_height[app.tab.index()] = c.y - app.content_top();
}

fn draw_switch(app: &mut App, x: i32, y: i32, on: bool) -> i32 {
    let track_w = app.dp(46);
    let track_h = app.dp(26);
    let r = Rect::new(x, y, track_w, track_h);
    app.surface.round_rect(r, track_h as f32 / 2.0, if on { GREEN } else { SWITCH_OFF });
    let knob_d = app.dp(20);
    let kx = if on { x + track_w - knob_d - app.dp(3) } else { x + app.dp(3) };
    let ky = y + (track_h - knob_d) / 2;
    app.surface.fill_circle(
        kx as f32 + knob_d as f32 / 2.0,
        ky as f32 + knob_d as f32 / 2.0,
        knob_d as f32 / 2.0,
        Color::rgb(255, 255, 255),
    );
    track_w
}

fn draw_config(app: &mut App) {
    let mut c = Cursor::card_start(app);
    if !app.has_access && !app.demo {
        empty_state(
            app,
            &mut c,
            "Cần quyền lưu trữ",
            "Cần quyền ghi bộ nhớ dùng chung để chỉnh sửa ltw.conf trong /storage/emulated/0/LTW.",
            true,
        );
    }
    let pad = app.dpf(CARD_PADDING);
    let title_px = app.dpf(14.5);
    let desc_px = app.dpf(11.5);

    let row_h = app.dp(64);
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, row_h);
    draw_card(app, r, BG1);
    let tel_title_h = app.text.line_height(title_px, true);
    draw_label(app, c.x + pad, c.y + pad, "Telemetry", title_px, true, TEXT);
    draw_label(app, c.x + pad, c.y + pad + tel_title_h + app.dpf(2.0), "Ghi số liệu hiệu năng vào LTW/telemetry", desc_px, false, TEXT_DIM);
    let sw_x = c.x as i32 + c.w as i32 - app.dp(CARD_PADDING) - app.dp(46);
    draw_switch(app, sw_x, c.y as i32 + (row_h - app.dp(26)) / 2, app.conf.telemetry_on());
    app.register(r.inset(0), Action::ToggleTelemetry);
    c.y += row_h as f32;
    c.next_card_y();

    let seg_card_h = app.dp(118);
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, seg_card_h);
    draw_card(app, r, BG1);
    let vs_title_h = app.text.line_height(title_px, true);
    draw_label(app, c.x + pad, c.y + pad, "Vsync / Giới hạn FPS", title_px, true, TEXT);
    draw_label(app, c.x + pad, c.y + pad + vs_title_h + app.dpf(2.0), "swap_interval — 0: tắt vsync (mở khoá FPS)", desc_px, false, TEXT_DIM);
    let opts: [(i32, &str); 3] = [(-1, "Theo app"), (0, "Tắt vsync"), (1, "Bật vsync")];
    let seg_y = c.y as i32 + app.dp(58);
    let seg_h = app.dp(40);
    let seg_w = (c.w as i32 - 2 * app.dp(CARD_PADDING)) / 3;
    let current = app.conf.swap_interval();
    for (i, (val, label)) in opts.iter().enumerate() {
        let sx = c.x as i32 + app.dp(CARD_PADDING) + i as i32 * seg_w;
        let sr = Rect::new(sx + 1, seg_y, seg_w - 2, seg_h);
        let active = current == *val;
        if active {
            app.surface.round_rect(sr, RADIUS_SMALL * app.scale, ACCENT);
        } else {
            app.surface.round_rect(sr, RADIUS_SMALL * app.scale, BG2);
        }
        let lpx = app.dpf(12.0);
        let lw = app.text.measure(label, lpx, active);
        let seg_lh = app.text.line_height(lpx, false);
        app.text.draw_top_left(
            &mut app.surface,
            sr.x as f32 + (sr.w as f32 - lw) / 2.0,
            sr.y as f32 + (sr.h as f32 - seg_lh) / 2.0,
            label,
            lpx,
            active,
            if active { Color::rgb(255, 255, 255) } else { TEXT_DIM },
        );
        app.register(sr, Action::SetSwapInterval(*val));
    }
    c.y += seg_card_h as f32;
    c.next_card_y();

    section_title(app, &mut c, "Thông tin");
    let conf_display = format!("ltw.conf: telemetry={}, swap_interval={}", app.conf.telemetry_on(), app.conf.swap_interval());
    let rows = [
        ("Giá trị đang dùng", conf_display),
        ("Thư mục dữ liệu", "/storage/emulated/0/LTW".to_string()),
        ("Giao diện", "Rust 100% — libltwui.so".to_string()),
    ];
    let row_px = app.dpf(12.5);
    let row_h = app.text.line_height(row_px, false) + app.dpf(10.0);
    let info_h = pad as i32 * 2 + (rows.len() as i32) * row_h as i32;
    let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, info_h);
    draw_card(app, r, BG1);
    let mut y = c.y + pad;
    for (k, v) in &rows {
        draw_label(app, c.x + pad, y, k, row_px, false, TEXT_FAINT);
        let vw = app.text.measure(v, row_px, true);
        let shown = app.text.ellipsize(v, c.w - 2.0 * pad - vw - app.dpf(8.0), row_px, true);
        let shown_w = app.text.measure(&shown, row_px, true);
        draw_label(app, c.x + c.w - pad - shown_w, y, &shown, row_px, true, TEXT);
        y += row_h;
    }
    c.y += info_h as f32;
    c.next_card_y();
    app.content_height[app.tab.index()] = c.y - app.content_top();
}

fn draw_log(app: &mut App) {
    let mut c = Cursor::card_start(app);
    let filters = ["Tất cả", "Cảnh báo", "Lỗi"];
    let chip_h = app.dp(32);
    let mut cx = c.x;
    for (i, f) in filters.iter().enumerate() {
        let cpx = app.dpf(12.0);
        let cw = app.text.measure(f, cpx, true) as i32 + app.dp(24);
        let r = Rect::new(cx as i32, c.y as i32, cw, chip_h);
        let active = app.log_filter == i;
        app.surface.round_rect(r, chip_h as f32 / 2.0, if active { ACCENT } else { BG2 });
        let lh = app.text.line_height(cpx, false);
        let fw = app.text.measure(f, cpx, true);
        app.text.draw_top_left(
            &mut app.surface,
            cx + (cw as f32 - fw) / 2.0,
            c.y + (chip_h as f32 - lh) / 2.0,
            f,
            cpx,
            active,
            if active { Color::rgb(255, 255, 255) } else { TEXT_DIM },
        );
        app.register(r, Action::LogFilter(i));
        cx += cw as f32 + app.dp(8) as f32;
    }
    c.advance(chip_h as f32 + app.dpf(10.0));

    let line_px = app.dpf(11.0);
    let line_h = app.text.line_height(line_px, false);
    let visible: Vec<&crate::data::LogLine> = app
        .log_lines
        .iter()
        .filter(|l| match app.log_filter {
            1 => l.level >= 1,
            2 => l.level >= 2,
            _ => true,
        })
        .collect();
    if visible.is_empty() {
        let msg = if app.has_access {
            "Chưa có dòng nhật ký nào."
        } else {
            "Cần quyền lưu trữ để đọc nhật ký từ LTW/logs/ltw.log."
        };
        draw_label(app, c.x, c.y, msg, line_px, false, TEXT_FAINT);
        c.advance(line_h);
    } else {
        let wrap_w = c.w - 2.0 * app.dpf(CARD_PADDING);
        let mut total_h = app.dpf(CARD_PADDING) * 2.0;
        let mut wrapped: Vec<(String, u8, String)> = Vec::new();
        for l in &visible {
            let shown = app.text.ellipsize(&l.text, wrap_w, line_px, false);
            total_h += line_h + app.dpf(4.0);
            wrapped.push((shown, l.level, l.text.chars().take(0).collect()));
        }
        let list_h = total_h as i32 + app.dp(8);
        let r = Rect::new(c.x as i32, c.y as i32, c.w as i32, list_h);
        draw_card(app, r, BG1);
        let mut y = c.y + app.dpf(CARD_PADDING);
        app.surface.push_clip(r);
        for (shown, level, _) in &wrapped {
            let color = match level {
                2 => ERR,
                1 => WARN,
                _ => TEXT_DIM,
            };
            draw_label(app, c.x + app.dpf(CARD_PADDING), y, shown, line_px, false, color);
            y += line_h + app.dpf(4.0);
        }
        app.surface.pop_clip();
        c.y += list_h as f32;
    }
    c.next_card_y();
    app.content_height[app.tab.index()] = c.y - app.content_top();
}
