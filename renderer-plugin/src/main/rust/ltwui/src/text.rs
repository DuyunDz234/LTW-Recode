use std::collections::HashMap;

use fontdue::{Font, FontSettings};

use crate::draw::Surface;

const REGULAR_TTF: &[u8] = include_bytes!("../fonts/NotoSans-Regular.ttf");
const BOLD_TTF: &[u8] = include_bytes!("../fonts/NotoSans-Bold.ttf");

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
struct GlyphKey {
    ch: char,
    px: u16,
    bold: bool,
}

struct CachedGlyph {
    xmin: i32,
    top_offset: i32,
    w: usize,
    h: usize,
    adv: f32,
    cov: Vec<u8>,
}

pub struct Text {
    regular: Font,
    bold: Font,
    glyphs: HashMap<GlyphKey, Option<CachedGlyph>>,
    advances: HashMap<(char, u16, bool), f32>,
    ascent_cache: HashMap<(u16, bool), f32>,
}

impl Text {
    pub fn new() -> Text {
        let settings = FontSettings {
            scale: 48.0,
            collection_index: 0,
            load_substitutions: true,
        };
        let regular = Font::from_bytes(REGULAR_TTF, settings).expect("regular font");
        let bold = Font::from_bytes(BOLD_TTF, settings).expect("bold font");
        Text {
            regular,
            bold,
            glyphs: HashMap::new(),
            advances: HashMap::new(),
            ascent_cache: HashMap::new(),
        }
    }

    fn font(&self, bold: bool) -> &Font {
        if bold {
            &self.bold
        } else {
            &self.regular
        }
    }

    pub fn ascent(&mut self, px: f32, bold: bool) -> f32 {
        let key = (px as u16, bold);
        if let Some(v) = self.ascent_cache.get(&key) {
            return *v;
        }
        let lm = self
            .font(bold)
            .horizontal_line_metrics(px)
            .map(|m| m.ascent)
            .unwrap_or(px * 0.8);
        self.ascent_cache.insert(key, lm);
        lm
    }

    pub fn line_height(&mut self, px: f32, bold: bool) -> f32 {
        let lm = self
            .font(bold)
            .horizontal_line_metrics(px)
            .map(|m| m.new_line_size)
            .unwrap_or(px * 1.2);
        lm.max(px * 1.15)
    }

    pub fn measure(&mut self, s: &str, px: f32, bold: bool) -> f32 {
        let mut w = 0.0f32;
        for ch in s.chars() {
            let key = (ch, px as u16, bold);
            let adv = match self.advances.get(&key) {
                Some(v) => *v,
                None => {
                    let v = self.font(bold).metrics(ch, px).advance_width;
                    self.advances.insert(key, v);
                    v
                }
            };
            w += adv;
        }
        w
    }

    pub fn ellipsize(&mut self, s: &str, max_w: f32, px: f32, bold: bool) -> String {
        if self.measure(s, px, bold) <= max_w {
            return s.to_string();
        }
        let mut out: String = s.chars().take_while(|_| true).collect();
        let chars: Vec<char> = s.chars().collect();
        out.clear();
        for &ch in &chars {
            let candidate_len = out.len() + ch.len_utf8();
            let mut candidate = String::with_capacity(candidate_len + 3);
            candidate.push_str(&out);
            candidate.push(ch);
            candidate.push('\u{2026}');
            if self.measure(&candidate, px, bold) > max_w {
                break;
            }
            out.push(ch);
        }
        out.push('\u{2026}');
        out
    }

    pub fn wrap(&mut self, s: &str, max_w: f32, px: f32, bold: bool) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for para in s.split('\n') {
            let mut cur = String::new();
            for word in para.split(' ') {
                let candidate = if cur.is_empty() {
                    word.to_string()
                } else {
                    format!("{} {}", cur, word)
                };
                if self.measure(&candidate, px, bold) <= max_w || cur.is_empty() {
                    cur = candidate;
                } else {
                    lines.push(cur);
                    cur = word.to_string();
                }
            }
            lines.push(cur);
        }
        lines
    }

    pub fn draw(&mut self, surf: &mut Surface, x: f32, baseline: f32, s: &str, px: f32, bold: bool, color: crate::theme::Color) {
        let font_bold = bold;
        let mut pen = x;
        for ch in s.chars() {
            let key = GlyphKey { ch, px: px as u16, bold: font_bold };
            if !self.glyphs.contains_key(&key) {
                let (m, cov) = self.font(bold).rasterize(ch, px);
                let entry = if cov.is_empty() {
                    None
                } else {
                    Some(CachedGlyph {
                        xmin: m.xmin,
                        top_offset: m.ymin + m.height as i32,
                        w: m.width,
                        h: m.height,
                        adv: m.advance_width,
                        cov,
                    })
                };
                self.glyphs.insert(key, entry);
            }
            let cached = self.glyphs.get(&key).unwrap();
            if let Some(g) = cached {
                if g.w > 0 && g.h > 0 {
                    let gx = pen as i32 + g.xmin;
                    let gy = baseline as i32 - g.top_offset;
                    surf.blit_coverage(gx, gy, g.w as i32, g.h as i32, &g.cov, color);
                }
                pen += g.adv;
            } else {
                pen += self.advance_only(ch, px, bold);
            }
        }
    }

    pub fn draw_top_left(&mut self, surf: &mut Surface, x: f32, y: f32, s: &str, px: f32, bold: bool, color: crate::theme::Color) {
        let baseline = y + self.ascent(px, bold);
        self.draw(surf, x, baseline, s, px, bold, color);
    }

    fn advance_only(&mut self, ch: char, px: f32, bold: bool) -> f32 {
        let key = (ch, px as u16, bold);
        match self.advances.get(&key) {
            Some(v) => *v,
            None => {
                let v = self.font(bold).metrics(ch, px).advance_width;
                self.advances.insert(key, v);
                v
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_loads_and_measures() {
        let mut t = Text::new();
        let w = t.measure("Hello", 16.0, false);
        assert!(w > 20.0 && w < 200.0);
        let w2 = t.measure("Hello", 16.0, true);
        assert!(w2 > 20.0 && w2 < 200.0);
    }

    #[test]
    fn vietnamese_glyphs_rasterize() {
        let mut t = Text::new();
        let mut s = Surface::new(400, 80);
        let before_nonzero = s.px.iter().filter(|&&v| v != 0).count();
        t.draw_top_left(&mut s, 10.0, 20.0, "Tổng quan — Đồ thị, Nút nghẽn: Nhật ký ựế", 20.0, true, crate::theme::TEXT);
        let after = s.px.iter().filter(|&&v| v != 0).count();
        assert!(after > before_nonzero + 500);
    }

    #[test]
    fn ellipsize_respects_width() {
        let mut t = Text::new();
        let s = t.ellipsize("Một chuỗi khá dài cần bị cắt ngắn", 100.0, 14.0, false);
        assert!(s.ends_with('\u{2026}'));
        assert!(t.measure(&s, 14.0, false) <= 100.0 + 1.0);
    }

    #[test]
    fn wrap_breaks_long_text() {
        let mut t = Text::new();
        let lines = t.wrap("aaa bbb ccc ddd eee fff ggg", 90.0, 14.0, false);
        assert!(lines.len() >= 3);
        for l in &lines {
            assert!(t.measure(l, 14.0, false) <= 90.0 + 14.0);
        }
    }
}
