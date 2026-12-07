#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }
    pub const fn hex(v: u32) -> Color {
        Color {
            r: ((v >> 16) & 0xFF) as u8,
            g: ((v >> 8) & 0xFF) as u8,
            b: (v & 0xFF) as u8,
            a: 255,
        }
    }
    pub fn with_alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }
    pub fn lerp(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t).round() as u8 };
        Color {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }
}

pub const BG0: Color = Color::hex(0x0B0E14);
pub const BG1: Color = Color::hex(0x121826);
pub const BG2: Color = Color::hex(0x1A2232);
pub const BG3: Color = Color::hex(0x232D42);
pub const STROKE: Color = Color::hex(0x27304A);
pub const STROKE_SOFT: Color = Color::hex(0x1C2334);

pub const ACCENT: Color = Color::hex(0x5B8CFF);
pub const GREEN: Color = Color::hex(0x3DDC97);
pub const WARN: Color = Color::hex(0xFFB454);
pub const ERR: Color = Color::hex(0xFF6B6B);
pub const PURPLE: Color = Color::hex(0xB18CFF);
pub const CYAN: Color = Color::hex(0x53D8E8);

pub const TEXT: Color = Color::hex(0xEAEFF7);
pub const TEXT_DIM: Color = Color::hex(0x98A3BA);
pub const TEXT_FAINT: Color = Color::hex(0x5D687C);

pub const SWITCH_OFF: Color = Color::hex(0x39435C);

pub const MARGIN: i32 = 16;
pub const CARD_GAP: i32 = 12;
pub const CARD_PADDING: i32 = 16;
pub const RADIUS: f32 = 16.0;
pub const RADIUS_SMALL: f32 = 10.0;
