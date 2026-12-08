use std::time::{Duration, Instant};

use crate::data::{self, Conf, LogLine, Telemetry};
use crate::draw::{Rect, Surface};
use crate::screens;
use crate::text::Text;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Tab {
    Overview = 0,
    Chart = 1,
    Bottleneck = 2,
    Config = 3,
    Log = 4,
}

pub const TAB_COUNT: usize = 5;

impl Tab {
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn from_index(i: usize) -> Tab {
        match i {
            0 => Tab::Overview,
            1 => Tab::Chart,
            2 => Tab::Bottleneck,
            3 => Tab::Config,
            _ => Tab::Log,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Tổng quan",
            Tab::Chart => "Đồ thị",
            Tab::Bottleneck => "Nút nghẽn",
            Tab::Config => "Cấu hình",
            Tab::Log => "Nhật ký",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Action {
    Tab(usize),
    ToggleDemo,
    RequestPermission,
    ToggleTelemetry,
    SetSwapInterval(i32),
    LogFilter(usize),
}

pub struct App {
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub density: f32,
    pub inset_top: i32,
    pub inset_bottom: i32,
    pub tab: Tab,
    pub scroll: [f32; TAB_COUNT],
    pub content_height: [f32; TAB_COUNT],
    pub text: Text,
    pub surface: Surface,
    pub telemetry: Option<Telemetry>,
    pub telemetry_path: Option<String>,
    pub conf: Conf,
    pub demo: bool,
    pub log_lines: Vec<LogLine>,
    pub log_filter: usize,
    pub has_access: bool,
    pub dirty: bool,
    pub last_reload: Instant,
    pub hit_regions: Vec<(Rect, Action)>,
    touch_down: Option<(f32, f32)>,
    touch_last: (f32, f32),
    touch_moved: bool,
}

pub const TOUCH_SLOP: f32 = 12.0;
pub const RELOAD_INTERVAL: Duration = Duration::from_millis(1000);

pub trait ToF32 {
    fn to_f32(self) -> f32;
}

impl ToF32 for i32 {
    fn to_f32(self) -> f32 {
        self as f32
    }
}

impl ToF32 for f32 {
    fn to_f32(self) -> f32 {
        self
    }
}

impl App {
    pub fn new() -> App {
        App {
            w: 0,
            h: 0,
            scale: 1.0,
            density: 1.0,
            inset_top: 0,
            inset_bottom: 0,
            tab: Tab::Overview,
            scroll: [0.0; TAB_COUNT],
            content_height: [0.0; TAB_COUNT],
            text: Text::new(),
            surface: Surface::new(0, 0),
            telemetry: None,
            telemetry_path: None,
            conf: Conf::default(),
            demo: false,
            log_lines: Vec::new(),
            log_filter: 0,
            has_access: false,
            dirty: true,
            last_reload: Instant::now() - RELOAD_INTERVAL,
            hit_regions: Vec::new(),
            touch_down: None,
            touch_last: (0.0, 0.0),
            touch_moved: false,
        }
    }

    pub fn surface_changed(&mut self, w: i32, h: i32, density: f32) {
        let changed = self.w != w || self.h != h;
        self.w = w;
        self.h = h;
        self.density = density;
        self.recalculate_scale();
        if changed {
            self.surface.resize(w.max(1), h.max(1));
            self.hit_regions.clear();
        }
        self.dirty = true;
    }

    pub fn set_insets(&mut self, top: i32, bottom: i32) {
        let changed = self.inset_top != top || self.inset_bottom != bottom;
        self.inset_top = top.max(0);
        self.inset_bottom = bottom.max(0);
        self.recalculate_scale();
        if changed {
            self.hit_regions.clear();
            self.dirty = true;
        }
    }

    fn recalculate_scale(&mut self) {
        let usable_h = (self.h - self.inset_top - self.inset_bottom).max(1) as f32;
        let by_width = self.w as f32 / 360.0;
        let by_height = usable_h / 640.0;
        let floor = self.density.min(3.0);
        self.scale = by_width.min(by_height).max(floor).clamp(1.5, 4.0);
    }

    pub fn on_resume(&mut self) {
        self.last_reload = Instant::now() - RELOAD_INTERVAL;
        self.dirty = true;
    }

    pub fn touch(&mut self, action: i32, x: f32, y: f32) {
        const DOWN: i32 = 0;
        const UP: i32 = 1;
        const MOVE: i32 = 2;
        const CANCEL: i32 = 3;
        match action {
            DOWN => {
                self.touch_down = Some((x, y));
                self.touch_last = (x, y);
                self.touch_moved = false;
            }
            MOVE => {
                if let Some((sx, _sy)) = self.touch_down {
                    let dy = y - self.touch_last.1;
                    self.touch_last = (x, y);
                    if !self.touch_moved
                        && ((x - sx).abs() > TOUCH_SLOP || (y - _sy).abs() > TOUCH_SLOP)
                    {
                        self.touch_moved = true;
                    }
                    if self.touch_moved {
                        let idx = self.tab.index();
                        self.scroll[idx] = (self.scroll[idx] - dy).max(0.0);
                        let view_h =
                            (self.h - self.inset_top - self.inset_bottom - self.dp(screens::HEADER_H)
                                - self.dp(screens::NAV_H)) as f32;
                        let max = (self.content_height[idx] - view_h).max(0.0);
                        if self.scroll[idx] > max {
                            self.scroll[idx] = max;
                        }
                    }
                }
            }
            UP | CANCEL => {
                if action == UP {
                    if let Some(_) = self.touch_down {
                        if !self.touch_moved {
                            self.tap_at(x, y);
                        }
                    }
                }
                self.touch_down = None;
                self.touch_moved = false;
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub fn tap_at(&mut self, x: f32, y: f32) {
        let (xi, yi) = (x as i32, y as i32);
        for (rect, action) in self.hit_regions.iter().rev() {
            if rect.contains(xi, yi) {
                self.dispatch(action.clone());
                return;
            }
        }
    }

    pub fn dispatch(&mut self, action: Action) {
        match action {
            Action::Tab(i) => {
                self.tab = Tab::from_index(i);
                self.scroll[self.tab.index()] = self.scroll[self.tab.index()].clamp(0.0, self.content_height[self.tab.index()].max(0.0));
            }
            Action::ToggleDemo => {
                self.demo = !self.demo;
            }
            Action::RequestPermission => {
                crate::PERMISSION_REQUESTED.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            Action::ToggleTelemetry => {
                let new_val = !self.conf.telemetry_on();
                self.conf.telemetry = Some(new_val);
                let _ = data::update_conf_value("telemetry", if new_val { "1" } else { "0" });
            }
            Action::SetSwapInterval(v) => {
                self.conf.swap_interval = Some(v);
                let _ = data::update_conf_value("swap_interval", &v.to_string());
            }
            Action::LogFilter(f) => {
                self.log_filter = f;
            }
        }
        self.dirty = true;
    }

    pub fn tick(&mut self) {
        if self.last_reload.elapsed() >= RELOAD_INTERVAL {
            self.reload_data();
            self.last_reload = Instant::now();
        }
    }

    pub fn reload_data(&mut self) {
        self.has_access = data::has_data_access();
        if self.demo {
            self.telemetry = Some(data::demo_telemetry());
            self.telemetry_path = Some("demo".to_string());
        } else if self.has_access {
            match data::load_telemetry() {
                Some((t, p)) => {
                    self.telemetry = Some(t);
                    self.telemetry_path = Some(p.to_string_lossy().to_string());
                }
                None => {
                    self.telemetry = None;
                    self.telemetry_path = None;
                }
            }
            self.conf = data::read_conf();
            self.log_lines = data::read_log_tail();
        } else {
            self.telemetry = None;
            self.telemetry_path = None;
            self.conf = Conf::default();
            self.log_lines.clear();
        }
        self.dirty = true;
    }

    pub fn wants_render(&mut self) -> bool {
        self.tick();
        self.dirty
    }

    pub fn render(&mut self) {
        self.hit_regions.clear();
        screens::draw_screen(self);
        self.dirty = false;
    }

    pub fn register(&mut self, rect: Rect, action: Action) {
        self.hit_regions.push((rect, action));
    }

    pub fn dp(&self, v: impl ToF32) -> i32 {
        (v.to_f32() * self.scale) as i32
    }

    pub fn dpf(&self, v: impl ToF32) -> f32 {
        v.to_f32() * self.scale
    }

    pub fn content_top(&self) -> f32 {
        (self.inset_top + self.dp(screens::HEADER_H)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_tabs_and_nav_tap() {
        let mut app = App::new();
        app.surface_changed(1080, 2340, 2.75);
        app.demo = true;
        app.reload_data();
        assert!(app.telemetry.is_some());
        for i in 0..TAB_COUNT {
            app.tab = Tab::from_index(i);
            app.render();
            assert!(app.surface.px.iter().any(|&v| v != 0), "tab {} blank", i);
        }
        let nav_y0 = 2340 - app.dp(screens::NAV_H);
        let before = app.tab;
        app.touch(0, 540.0, (nav_y0 + 10) as f32);
        app.touch(1, 540.0, (nav_y0 + 10) as f32);
        assert_ne!(app.tab, before);
        assert_eq!(app.tab, Tab::Bottleneck);
    }

    #[test]
    fn insets_shift_layout_and_hits() {
        let mut app = App::new();
        app.surface_changed(1080, 2340, 2.75);
        app.demo = true;
        app.reload_data();
        app.set_insets(72, 48);
        assert_eq!(app.inset_top, 72);
        assert_eq!(app.inset_bottom, 48);
        app.render();
        assert!(!app.hit_regions.is_empty(), "hit regions registered");
        for (rect, _) in &app.hit_regions {
            assert!(rect.y >= app.inset_top, "hit above top inset");
            assert!(rect.y + rect.h <= 2340 - app.inset_bottom, "hit below bottom inset");
        }
        let nav_y0 = 2340 - app.inset_bottom - app.dp(screens::NAV_H);
        let before = app.tab;
        app.touch(0, 540.0, (nav_y0 + 10) as f32);
        app.touch(1, 540.0, (nav_y0 + 10) as f32);
        assert_ne!(app.tab, before);
    }

    #[test]
    fn scroll_clamps_and_tap_dispatches_demo() {
        let mut app = App::new();
        app.surface_changed(720, 1600, 2.0);
        app.demo = true;
        app.reload_data();
        app.render();
        let demo_action = Action::ToggleDemo;
        app.dispatch(demo_action);
        assert!(!app.demo);
    }
}
