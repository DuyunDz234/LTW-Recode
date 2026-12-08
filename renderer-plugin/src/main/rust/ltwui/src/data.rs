use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub const LOG_TAIL_BYTES: usize = 65536;

#[derive(Clone, Debug, Default)]
pub struct Counters {
    pub draw_calls: u64,
    pub shader_compiles: u64,
    pub shader_compile_us: u64,
    pub uploads: u64,
    pub upload_bytes: u64,
    pub texcache_hits: u64,
    pub texcache_misses: u64,
    pub drawbuffers_saved: u64,
    pub gl_errors: u64,
    pub ring_waits: u64,
    pub ring_fallbacks: u64,
    pub gpu_us_total: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stalls {
    pub ge100: u32,
    pub ge250: u32,
    pub ge500: u32,
    pub ge1000: u32,
}

#[derive(Clone, Debug)]
pub struct Telemetry {
    pub version: u64,
    pub timestamp_us: u64,
    pub interval_ms: u64,
    pub frames: u32,
    pub avg_fps: f64,
    pub fps_p1: f64,
    pub fps_p01: f64,
    pub jitter_pct: f64,
    pub spike_pct: f64,
    pub stability: f64,
    pub median_us: u64,
    pub max_us: u64,
    pub bottleneck: String,
    pub counters: Counters,
    pub stalls: Stalls,
    pub self_overhead_ns_per_frame: f64,
    pub recent_frames: Vec<u32>,
}

impl Default for Telemetry {
    fn default() -> Telemetry {
        Telemetry {
            version: 0,
            timestamp_us: 0,
            interval_ms: 0,
            frames: 0,
            avg_fps: 0.0,
            fps_p1: 0.0,
            fps_p01: 0.0,
            jitter_pct: 0.0,
            spike_pct: 0.0,
            stability: 0.0,
            median_us: 0,
            max_us: 0,
            bottleneck: "unknown".to_string(),
            counters: Counters::default(),
            stalls: Stalls::default(),
            self_overhead_ns_per_frame: 0.0,
            recent_frames: Vec::new(),
        }
    }
}

pub fn base_dir() -> PathBuf {
    match std::env::var("LTW_BASE_DIR") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from("/storage/emulated/0/LTW"),
    }
}

pub fn telemetry_candidates() -> Vec<PathBuf> {
    let base = base_dir();
    let mut out = Vec::new();
    if let Ok(v) = std::env::var("LTW_TELEMETRY_FILE") {
        if !v.is_empty() {
            out.push(PathBuf::from(v));
        }
    }
    out.push(base.join("telemetry").join("telemetry-current.json"));
    out.push(PathBuf::from("/sdcard/Documents/LTW/telemetry.json"));
    out.push(PathBuf::from("/sdcard/LTW/telemetry.json"));
    out
}

fn newest_session_file(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut best: Option<(String, PathBuf)> = None;
    for e in entries.flatten() {
        let path = e.path();
        let name = match path.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };
        if !name.starts_with("telemetry-") || !name.ends_with(".json") {
            continue;
        }
        if best.as_ref().map_or(true, |(n, _)| name > *n) {
            best = Some((name, path));
        }
    }
    best.map(|(_, p)| p)
}

pub fn has_data_access() -> bool {
    let base = base_dir();
    fs::metadata(&base).map(|m| m.is_dir()).unwrap_or(false)
}

pub fn parse_telemetry(json: &str) -> Option<Telemetry> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut t = Telemetry::default();
    t.version = v.get("version").and_then(Value::as_u64).unwrap_or(0);
    t.timestamp_us = v.get("timestamp_us").and_then(Value::as_u64).unwrap_or(0);
    t.interval_ms = v.get("interval_ms").and_then(Value::as_u64).unwrap_or(0);
    t.frames = v.get("frames").and_then(Value::as_u64).unwrap_or(0) as u32;
    t.avg_fps = v.get("avg_fps").and_then(Value::as_f64).unwrap_or(0.0);
    t.fps_p1 = v.get("fps_p1").and_then(Value::as_f64).unwrap_or(0.0);
    t.fps_p01 = v.get("fps_p01").and_then(Value::as_f64).unwrap_or(0.0);
    t.jitter_pct = v.get("jitter_pct").and_then(Value::as_f64).unwrap_or(0.0);
    t.spike_pct = v.get("spike_pct").and_then(Value::as_f64).unwrap_or(0.0);
    t.stability = v.get("stability").and_then(Value::as_f64).unwrap_or(0.0);
    t.median_us = v.get("median_us").and_then(Value::as_u64).unwrap_or(0);
    t.max_us = v.get("max_us").and_then(Value::as_u64).unwrap_or(0);
    t.bottleneck = v
        .get("bottleneck")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    t.self_overhead_ns_per_frame = v
        .get("self_overhead_ns_per_frame")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if let Some(c) = v.get("counters") {
        let g = |k: &str| c.get(k).and_then(Value::as_u64).unwrap_or(0);
        t.counters = Counters {
            draw_calls: g("draw_calls"),
            shader_compiles: g("shader_compiles"),
            shader_compile_us: g("shader_compile_us"),
            uploads: g("uploads"),
            upload_bytes: g("upload_bytes"),
            texcache_hits: g("texcache_hits"),
            texcache_misses: g("texcache_misses"),
            drawbuffers_saved: g("drawbuffers_saved"),
            gl_errors: g("gl_errors"),
            ring_waits: g("ring_waits"),
            ring_fallbacks: g("ring_fallbacks"),
            gpu_us_total: g("gpu_us_total"),
        };
    }
    if let Some(s) = v.get("stalls") {
        let g = |k: &str| s.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
        t.stalls = Stalls {
            ge100: g("ge100"),
            ge250: g("ge250"),
            ge500: g("ge500"),
            ge1000: g("ge1000"),
        };
    }
    if let Some(arr) = v.get("recent_frames").and_then(Value::as_array) {
        t.recent_frames = arr
            .iter()
            .filter_map(Value::as_u64)
            .map(|x| x as u32)
            .collect();
    }
    if json.len() < 5 {
        return None;
    }
    Some(t)
}

/// Newest session file first, then fixed fallback paths.
pub fn load_telemetry() -> Option<(Telemetry, PathBuf)> {
    let base = base_dir();
    if let Some(f) = newest_session_file(&base.join("telemetry")) {
        if let Ok(txt) = fs::read_to_string(&f) {
            if let Some(t) = parse_telemetry(&txt) {
                return Some((t, f));
            }
        }
    }
    for p in telemetry_candidates() {
        if p == base.join("telemetry").join("telemetry-current.json") {
            continue;
        }
        if let Ok(txt) = fs::read_to_string(&p) {
            if let Some(t) = parse_telemetry(&txt) {
                return Some((t, p));
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conf {
    pub telemetry: Option<bool>,
    pub swap_interval: Option<i32>,
}

impl Default for Conf {
    fn default() -> Conf {
        Conf {
            telemetry: None,
            swap_interval: None,
        }
    }
}

impl Conf {
    pub fn telemetry_on(&self) -> bool {
        self.telemetry.unwrap_or(true)
    }
    pub fn swap_interval(&self) -> i32 {
        self.swap_interval.unwrap_or(0)
    }
}

pub fn parse_conf(text: &str) -> Conf {
    let mut c = Conf::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(eq) = line.find('=') {
            let key = line[..eq].trim();
            let val = line[eq + 1..].trim();
            match key {
                "telemetry" => c.telemetry = Some(val == "1" || val.eq_ignore_ascii_case("true")),
                "swap_interval" => {
                    c.swap_interval = val.parse::<i32>().ok().filter(|v| (-1..=4).contains(v))
                }
                _ => {}
            }
        }
    }
    c
}

pub fn read_conf() -> Conf {
    let path = base_dir().join("ltw.conf");
    match fs::read_to_string(&path) {
        Ok(t) => parse_conf(&t),
        Err(_) => Conf::default(),
    }
}

pub fn conf_path() -> PathBuf {
    base_dir().join("ltw.conf")
}

pub fn update_conf_value(key: &str, value: &str) -> std::io::Result<()> {
    let path = conf_path();
    let mut lines: Vec<String> = match fs::read_to_string(&path) {
        Ok(t) => t.lines().map(|l| l.to_string()).collect(),
        Err(_) => vec!["# LTW config".to_string()],
    };
    let mut replaced = false;
    for line in lines.iter_mut() {
        let trimmed = line.trim_start();
        if trimmed.starts_with(key) && trimmed[key.len()..].starts_with('=') {
            *line = format!("{}={}", key, value);
            replaced = true;
        }
    }
    if !replaced {
        lines.push(format!("{}={}", key, value));
    }
    let mut body = lines.join("\n");
    if !body.ends_with('\n') {
        body.push('\n');
    }
    let tmp = path.with_extension("conf.tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, &path)
}

pub struct LogLine {
    pub text: String,
    pub level: u8,
}

pub fn read_log_tail() -> Vec<LogLine> {
    let path = base_dir().join("logs").join("ltw.log");
    let data = match fs::metadata(&path) {
        Ok(m) => {
            let len = m.len() as usize;
            let start = len.saturating_sub(LOG_TAIL_BYTES);
            let mut f = match fs::File::open(&path) {
                Ok(f) => f,
                Err(_) => return Vec::new(),
            };
            use std::io::{Read, Seek, SeekFrom};
            if start > 0 && f.seek(SeekFrom::Start(start as u64)).is_err() {
                return Vec::new();
            }
            let mut buf = Vec::new();
            if f.read_to_end(&mut buf).is_err() {
                return Vec::new();
            }
            if start > 0 {
                if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                    buf.drain(..=pos);
                }
            }
            buf
        }
        Err(_) => return Vec::new(),
    };
    let all: Vec<String> = String::from_utf8_lossy(&data)
        .lines()
        .map(|l| l.to_string())
        .collect();
    let start = all.len().saturating_sub(400);
    all[start..]
        .iter()
        .map(|l| {
            let level = if l.contains("ERROR") || l.contains("[E]") {
                2
            } else if l.contains("WARN") || l.contains("[W]") {
                1
            } else {
                0
            };
            LogLine {
                text: l.chars().take(300).collect(),
                level,
            }
        })
        .collect()
}

pub fn demo_telemetry() -> Telemetry {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis())
        .unwrap_or(0);
    let wobble = (nanos as f64 / 1000.0).sin() * 6.0;
    let mut t = Telemetry::default();
    t.version = 1;
    t.frames = 120;
    t.interval_ms = 1000;
    t.avg_fps = 118.0 + wobble;
    t.fps_p1 = 96.0;
    t.fps_p01 = 71.0;
    t.jitter_pct = 7.5 - wobble * 0.2;
    t.spike_pct = 1.8;
    t.stability = 93.0 + wobble * 0.15;
    t.median_us = 8420;
    t.max_us = 41200;
    t.bottleneck = "cpu-bound".to_string();
    t.self_overhead_ns_per_frame = 210.4;
    t.counters = Counters {
        draw_calls: 184_223,
        shader_compiles: 612,
        shader_compile_us: 8_412_310,
        uploads: 9_877,
        upload_bytes: 734_003_200,
        texcache_hits: 152_097,
        texcache_misses: 1_204,
        drawbuffers_saved: 42_511,
        gl_errors: 0,
        ring_waits: 87,
        ring_fallbacks: 3,
        gpu_us_total: 96_112_400,
    };
    let mut seed = nanos as u32;
    let mut frames = Vec::with_capacity(120);
    for i in 0..120 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((seed >> 16) % 900) as u32;
        let base = if i % 37 == 0 { 34_000 } else { 8_000 };
        frames.push(base + noise);
    }
    t.recent_frames = frames;
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    const SAMPLE: &str = r#"{"version":1,"timestamp_us":172,"interval_ms":1000,"frames":60,
    "avg_fps":59.9,"fps_p1":55.1,"fps_p01":31.0,"jitter_pct":12.5,"spike_pct":3.0,
    "stability":88.2,"median_us":16500,"max_us":41000,"bottleneck":"gpu-bound",
    "counters":{"draw_calls":1000,"shader_compiles":2,"shader_compile_us":100,
    "uploads":3,"upload_bytes":4096,"texcache_hits":9,"texcache_misses":1,
    "drawbuffers_saved":5,"gl_errors":0,"ring_waits":2,"ring_fallbacks":1,"gpu_us_total":900000},
    "self_overhead_ns_per_frame":150.5,"events":[],"recent_frames":[16600,16700,32000]}"#;

    #[test]
    fn parses_full_schema() {
        let t = parse_telemetry(SAMPLE).unwrap();
        assert_eq!(t.frames, 60);
        assert!((t.avg_fps - 59.9).abs() < 0.01);
        assert_eq!(t.bottleneck, "gpu-bound");
        assert_eq!(t.counters.draw_calls, 1000);
        assert_eq!(t.recent_frames.len(), 3);
        assert_eq!(t.recent_frames[2], 32000);
        assert_eq!(t.median_us, 16500);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_telemetry("not json").is_none());
        assert!(parse_telemetry("").is_none());
    }

    #[test]
    fn conf_parse() {
        let c = parse_conf("# LTW config\ntelemetry=0\nswap_interval=1\n");
        assert_eq!(c.telemetry, Some(false));
        assert_eq!(c.swap_interval, Some(1));
        let c2 = parse_conf("");
        assert_eq!(c2.telemetry, None);
        assert_eq!(c2.telemetry_on(), true);
        assert_eq!(c2.swap_interval(), 0);
        let c3 = parse_conf("swap_interval=9");
        assert_eq!(c3.swap_interval, None);
    }

    #[test]
    fn conf_roundtrip_atomic() {
        let _g = ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("ltwui-conf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("LTW_BASE_DIR", &dir);
        assert_eq!(read_conf().swap_interval(), 0);
        update_conf_value("swap_interval", "1").unwrap();
        assert_eq!(read_conf().swap_interval, Some(1));
        update_conf_value("telemetry", "0").unwrap();
        let c = read_conf();
        assert_eq!(c.telemetry, Some(false));
        assert_eq!(c.swap_interval, Some(1));
        let text = std::fs::read_to_string(dir.join("ltw.conf")).unwrap();
        assert!(text.starts_with("# LTW config"));
        std::env::remove_var("LTW_BASE_DIR");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn log_tail_parses_levels() {
        let _g = ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("ltwui-log-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        std::fs::write(dir.join("logs").join("ltw.log"), "INFO ok\nWARN careful\nERROR bad\nplain\n")
            .unwrap();
        std::env::set_var("LTW_BASE_DIR", &dir);
        let lines = read_log_tail();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].level, 0);
        assert_eq!(lines[1].level, 1);
        assert_eq!(lines[2].level, 2);
        std::env::remove_var("LTW_BASE_DIR");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn demo_has_frames() {
        let t = demo_telemetry();
        assert_eq!(t.recent_frames.len(), 120);
        assert!(t.avg_fps > 100.0);
    }
}
