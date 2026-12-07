use crate::theme::Color;

#[derive(Copy, Clone, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn inset(&self, d: i32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2 * d).max(0), (self.h - 2 * d).max(0))
    }
}

#[inline]
fn blend(dst: &mut [u8], c: Color, cov: f32) {
    if cov <= 0.0 {
        return;
    }
    let alpha = (c.a as f32 / 255.0) * cov.clamp(0.0, 1.0);
    if alpha >= 1.0 {
        dst[0] = c.r;
        dst[1] = c.g;
        dst[2] = c.b;
        dst[3] = 255;
        return;
    }
    let inv = 1.0 - alpha;
    dst[0] = (c.r as f32 * alpha + dst[0] as f32 * inv).round() as u8;
    dst[1] = (c.g as f32 * alpha + dst[1] as f32 * inv).round() as u8;
    dst[2] = (c.b as f32 * alpha + dst[2] as f32 * inv).round() as u8;
    dst[3] = ((c.a as f32 * alpha + dst[3] as f32 * inv).round() as u8).max(dst[3]);
}

pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    clip: (i32, i32, i32, i32),
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Surface {
        Surface {
            w,
            h,
            px: vec![0; (w.max(0) as usize) * (h.max(0) as usize) * 4],
            clip: (0, 0, w, h),
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w;
        self.h = h;
        self.px = vec![0; (w.max(0) as usize) * (h.max(0) as usize) * 4];
        self.clip = (0, 0, w, h);
    }

    #[allow(dead_code)]
    pub fn clear(&mut self, c: Color) {
        for chunk in self.px.chunks_exact_mut(4) {
            chunk[0] = c.r;
            chunk[1] = c.g;
            chunk[2] = c.b;
            chunk[3] = 255;
        }
        self.clip = (0, 0, self.w, self.h);
    }

    pub fn push_clip(&mut self, r: Rect) {
        let (cx0, cy0, cx1, cy1) = self.clip;
        let x0 = (cx0).max(r.x);
        let y0 = (cy0).max(r.y);
        let x1 = cx1.min(r.x + r.w);
        let y1 = cy1.min(r.y + r.h);
        self.clip = (x0, y0, x1.max(x0), y1.max(y0));
    }

    pub fn pop_clip(&mut self) {
        self.clip = (0, 0, self.w, self.h);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if c.a == 0 {
            return;
        }
        let (cx0, cy0, cx1, cy1) = self.clip;
        let x0 = x.max(cx0);
        let y0 = y.max(cy0);
        let x1 = (x + w).min(cx1);
        let y1 = (y + h).min(cy1);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for py in y0..y1 {
            let row = (py as usize) * (self.w as usize);
            for px in x0..x1 {
                let i = (row + px as usize) * 4;
                blend(&mut self.px[i..i + 4], c, 1.0);
            }
        }
    }

    pub fn round_rect(&mut self, r: Rect, radius: f32, c: Color) {
        self.round_rect_impl(r, radius, c, None);
    }

    #[allow(dead_code)]
    pub fn round_rect_gradient(&mut self, r: Rect, radius: f32, top: Color, bottom: Color) {
        self.round_rect_impl(r, radius, top, Some(bottom));
    }

    fn round_rect_impl(&mut self, r: Rect, radius: f32, c: Color, bottom: Option<Color>) {
        if c.a == 0 && bottom.map_or(true, |b| b.a == 0) {
            return;
        }
        let radius = radius.min(r.w as f32 * 0.5).min(r.h as f32 * 0.5);
        let (cx0, cy0, cx1, cy1) = self.clip;
        let x0 = r.x.max(cx0);
        let y0 = r.y.max(cy0);
        let x1 = (r.x + r.w).min(cx1);
        let y1 = (r.y + r.h).min(cy1);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let mid_x = r.x as f32 + r.w as f32 * 0.5;
        let mid_y = r.y as f32 + r.h as f32 * 0.5;
        let half_w = r.w as f32 * 0.5 - radius;
        let half_h = r.h as f32 * 0.5 - radius;
        let row_stride = self.w as usize;
        for py in y0..y1 {
            let qy = ((py as f32 + 0.5) - mid_y).abs() - half_h;
            let t = if r.h <= 1 {
                0.0
            } else {
                (py - r.y) as f32 / (r.h - 1) as f32
            };
            let row_c = match bottom {
                Some(b) => c.lerp(b, t),
                None => c,
            };
            let row = (py as usize) * row_stride;
            for px in x0..x1 {
                let qx = ((px as f32 + 0.5) - mid_x).abs() - half_w;
                let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
                let inside = qx.max(qy).min(0.0);
                let dist = outside + inside - radius;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let i = (row + px as usize) * 4;
                    blend(&mut self.px[i..i + 4], row_c, cov);
                }
            }
        }
    }

    pub fn ring_arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
        start_angle: f32,
        sweep: f32,
        c: Color,
    ) {
        if c.a == 0 || sweep == 0.0 {
            return;
        }
        let x0 = ((cx - radius - thickness) as i32 - 1).max(self.clip.0);
        let y0 = ((cy - radius - thickness) as i32 - 1).max(self.clip.1);
        let x1 = ((cx + radius + thickness) as i32 + 2).min(self.clip.2);
        let y1 = ((cy + radius + thickness) as i32 + 2).min(self.clip.3);
        let half_t = thickness * 0.5;
        let two_pi = std::f32::consts::PI * 2.0;
        let row_stride = self.w as usize;
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            let row = (py as usize) * row_stride;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let dx = fx - cx;
                let dy = fy - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov_r = (half_t + 0.5 - (dist - radius).abs()).clamp(0.0, 1.0);
                if cov_r <= 0.0 {
                    continue;
                }
                let mut ang = dy.atan2(dx) - start_angle;
                while ang < 0.0 {
                    ang += two_pi;
                }
                while ang >= two_pi {
                    ang -= two_pi;
                }
                if ang > sweep && sweep < two_pi {
                    continue;
                }
                let feather = if dist > 1.0 { 1.0 / dist } else { 1.0 };
                let cov_a = ((sweep - ang) / feather).clamp(0.0, 1.0);
                let cov = cov_r * cov_a;
                if cov > 0.0 {
                    let i = (row + px as usize) * 4;
                    blend(&mut self.px[i..i + 4], c, cov);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Color) {
        self.ring_arc(cx, cy, radius, radius * 2.0, 0.0, std::f32::consts::PI * 2.0, c);
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, c: Color) {
        self.fill_rect(x, y, w, 1, c);
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Color) {
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as i32).max(1);
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let x = x0 + (x1 - x0) * t;
            let y = y0 + (y1 - y0) * t;
            self.fill_circle(x, y, width * 0.5, c);
        }
    }

    pub fn blit_coverage(&mut self, x: i32, y: i32, w: i32, h: i32, cov: &[u8], c: Color) {
        let (cx0, cy0, cx1, cy1) = self.clip;
        let row_stride = self.w as usize;
        for gy in 0..h {
            let py = y + gy;
            if py < cy0 || py >= cy1 {
                continue;
            }
            for gx in 0..w {
                let ppx = x + gx;
                if ppx < cx0 || ppx >= cx1 {
                    continue;
                }
                let a = cov[(gy * w + gx) as usize] as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let i = ((py as usize) * row_stride + ppx as usize) * 4;
                blend(&mut self.px[i..i + 4], c, a);
            }
        }
    }

    pub fn copy_into(&self, dst: &mut [u8]) {
        let n = self.px.len().min(dst.len());
        dst[..n].copy_from_slice(&self.px[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_sets_pixels() {
        let mut s = Surface::new(10, 10);
        s.fill_rect(2, 2, 4, 4, Color::rgb(255, 0, 0));
        let i = (3 * 10 + 3) * 4;
        assert_eq!(&s.px[i..i + 3], &[255, 0, 0]);
        assert_eq!(s.px[i + 3], 255);
        assert_eq!(&s.px[0..3], &[0, 0, 0]);
    }

    #[test]
    fn clip_restricts_fill() {
        let mut s = Surface::new(10, 10);
        s.push_clip(Rect::new(0, 0, 4, 10));
        s.fill_rect(0, 0, 10, 10, Color::rgb(0, 255, 0));
        let i = (5 * 10 + 6) * 4;
        assert_eq!(&s.px[i..i + 3], &[0, 0, 0]);
        let j = (5 * 10 + 2) * 4;
        assert_eq!(s.px[j + 1], 255);
        s.pop_clip();
    }

    #[test]
    fn round_rect_corners_transparent() {
        let mut s = Surface::new(40, 40);
        s.round_rect(Rect::new(4, 4, 32, 32), 10.0, Color::rgb(0, 0, 255));
        let corner = (5 * 40 + 5) * 4;
        assert_eq!(s.px[corner], 0);
        let center = (20 * 40 + 20) * 4;
        assert_eq!(s.px[center + 2], 255);
    }

    #[test]
    fn gradient_interpolates() {
        let mut s = Surface::new(10, 100);
        s.round_rect_gradient(
            Rect::new(0, 0, 10, 100),
            0.0,
            Color::rgb(0, 0, 0),
            Color::rgb(200, 200, 200),
        );
        let top = (5 * 10 + 5) * 4;
        let bottom = (95 * 10 + 5) * 4;
        assert!(s.px[bottom] > s.px[top] + 150);
    }

    #[test]
    fn copy_into_matches_len() {
        let mut s = Surface::new(4, 4);
        s.clear(Color::rgb(9, 9, 9));
        let mut dst = vec![0u8; 4 * 4 * 4];
        s.copy_into(&mut dst);
        assert_eq!(dst[0], 9);
        assert_eq!(dst[63], 255);
    }
}
