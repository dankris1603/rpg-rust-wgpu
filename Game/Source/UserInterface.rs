use bytemuck::{Pod, Zeroable};

pub mod uistyle {
    pub const OVERLAY_DIM: [f32; 4] = [0.04, 0.05, 0.08, 0.72];
    pub const PANEL_BG: [f32; 4] = [0.10, 0.11, 0.15, 0.94];
    pub const BUTTON_BG: [f32; 4] = [0.16, 0.18, 0.24, 0.96];
    pub const BUTTON_HOVER: [f32; 4] = [0.24, 0.27, 0.36, 1.0];
    pub const BORDER: [f32; 4] = [0.30, 0.33, 0.42, 1.0];
    pub const ACCENT: [f32; 4] = [0.95, 0.72, 0.22, 1.0];
    pub const TEXT: [f32; 4] = [0.94, 0.95, 0.97, 1.0];
    pub const MUTED_TEXT: [f32; 4] = [0.68, 0.72, 0.80, 1.0];
    #[allow(dead_code)]
    pub const DANGER: [f32; 4] = [0.85, 0.22, 0.22, 1.0];
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub mode: f32,
}

impl UiVertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<UiVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

pub struct UiInput {
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub clicked: bool,
    pub right_clicked: bool,
    pub left_held: bool,
    pub right_held: bool,
}

pub struct UiDrawList {
    pub vertices: Vec<UiVertex>,
    pub indices: Vec<u32>,
    pub any_hovered: bool,
    pub any_clicked: bool,
}

impl UiDrawList {
    pub fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(2048),
            indices: Vec::with_capacity(3072),
            any_hovered: false,
            any_clicked: false,
        }
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.any_hovered = false;
        self.any_clicked = false;
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&[
            UiVertex { pos: [x, y], uv: [0.0, 0.0], color, mode: 0.0 },
            UiVertex { pos: [x + w, y], uv: [1.0, 0.0], color, mode: 0.0 },
            UiVertex { pos: [x + w, y + h], uv: [1.0, 1.0], color, mode: 0.0 },
            UiVertex { pos: [x, y + h], uv: [0.0, 1.0], color, mode: 0.0 },
        ]);
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn rect_outline(&mut self, x: f32, y: f32, w: f32, h: f32, thickness: f32, color: [f32; 4]) {
        self.rect(x, y, w, thickness, color);
        self.rect(x, y + h - thickness, w, thickness, color);
        self.rect(x, y, thickness, h, color);
        self.rect(x + w - thickness, y, thickness, h, color);
    }

    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x, y, w, h, uistyle::PANEL_BG);
        self.rect_outline(x, y, w, h, 2.0, uistyle::BORDER);
    }

    pub fn text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        let char_w = 5.0 * scale;
        let char_h = 7.0 * scale;
        let advance = 6.0 * scale;
        let mut cursor_x = x;

        for ch in text.chars() {
            let ascii = normalize_char(ch);
            if ascii != b' ' {
                let idx = (ascii.saturating_sub(32) as usize).min(95);
                let col = (idx % 16) as f32;
                let row = (idx / 16) as f32;

                let u0 = col / 16.0;
                let v0 = row / 6.0;
                let u1 = (col + 5.0 / 6.0) / 16.0;
                let v1 = (row + 7.0 / 8.0) / 6.0;

                let base = self.vertices.len() as u32;
                self.vertices.extend_from_slice(&[
                    UiVertex { pos: [cursor_x, y], uv: [u0, v0], color, mode: 1.0 },
                    UiVertex { pos: [cursor_x + char_w, y], uv: [u1, v0], color, mode: 1.0 },
                    UiVertex { pos: [cursor_x + char_w, y + char_h], uv: [u1, v1], color, mode: 1.0 },
                    UiVertex { pos: [cursor_x, y + char_h], uv: [u0, v1], color, mode: 1.0 },
                ]);
                self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            cursor_x += advance;
        }
    }

    pub fn text_centered(&mut self, center_x: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        let count = text.chars().count() as f32;
        let width = (count * 6.0 - 1.0).max(0.0) * scale;
        self.text(center_x - width * 0.5, y, scale, color, text);
    }

    pub fn button(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        input: &UiInput,
    ) -> bool {
        let hovered = input.mouse_x >= x
            && input.mouse_x <= x + w
            && input.mouse_y >= y
            && input.mouse_y <= y + h;
        if hovered {
            self.any_hovered = true;
            if input.clicked {
                self.any_clicked = true;
            }
        }

        let bg = if hovered {
            uistyle::BUTTON_HOVER
        } else {
            uistyle::BUTTON_BG
        };
        let border = if hovered {
            uistyle::ACCENT
        } else {
            uistyle::BORDER
        };

        self.rect(x, y, w, h, bg);
        self.rect_outline(x, y, w, h, 2.0, border);

        let scale = 2.4;
        let text_y = y + (h - 7.0 * scale) * 0.5;
        let text_color = if hovered { uistyle::ACCENT } else { uistyle::TEXT };
        self.text_centered(x + w * 0.5, text_y, scale, text_color, label);

        hovered && input.clicked
    }

    pub fn compact_button(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        selected: bool,
        input: &UiInput,
    ) -> (bool, bool) {
        let hovered = input.mouse_x >= x
            && input.mouse_x <= x + w
            && input.mouse_y >= y
            && input.mouse_y <= y + h;
        if hovered {
            self.any_hovered = true;
            if input.clicked {
                self.any_clicked = true;
            }
        }

        let bg = if selected {
            [0.24, 0.22, 0.14, 0.98]
        } else if hovered {
            uistyle::BUTTON_HOVER
        } else {
            uistyle::BUTTON_BG
        };
        let border = if selected || hovered {
            uistyle::ACCENT
        } else {
            uistyle::BORDER
        };

        self.rect(x, y, w, h, bg);
        self.rect_outline(x, y, w, h, 1.5, border);

        let scale = 1.65;
        let text_y = y + (h - 7.0 * scale) * 0.5;
        let text_color = if selected || hovered {
            uistyle::ACCENT
        } else {
            uistyle::TEXT
        };
        self.text_centered(x + w * 0.5, text_y, scale, text_color, label);

        (hovered && input.clicked, hovered && input.right_clicked)
    }

    pub fn slider_f32(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        input: &UiInput,
    ) -> bool {
        self.text(x, y, 1.5, uistyle::MUTED_TEXT, label);
        let bar_y = y + 15.0;
        let bar_h = 14.0;
        let hovered = input.mouse_x >= x
            && input.mouse_x <= x + w
            && input.mouse_y >= bar_y - 3.0
            && input.mouse_y <= bar_y + bar_h + 3.0;

        let mut changed = false;
        if hovered && (input.clicked || input.left_held) {
            let t = ((input.mouse_x - x) / w.max(1.0)).clamp(0.0, 1.0);
            *value = min + (max - min) * t;
            changed = true;
        }

        let ratio = ((*value - min) / (max - min).max(0.0001)).clamp(0.0, 1.0);
        self.rect(x, bar_y, w, bar_h, [0.12, 0.13, 0.18, 1.0]);
        self.rect(x, bar_y, w * ratio, bar_h, uistyle::ACCENT);
        self.rect_outline(
            x,
            bar_y,
            w,
            bar_h,
            1.2,
            if hovered { uistyle::ACCENT } else { uistyle::BORDER },
        );
        changed
    }
}

fn normalize_char(ch: char) -> u8 {
    match ch {
        'á' | 'à' | 'ã' | 'â' => b'a',
        'Á' | 'À' | 'Ã' | 'Â' => b'A',
        'é' | 'ê' => b'e',
        'É' | 'Ê' => b'E',
        'í' => b'i',
        'Í' => b'I',
        'ó' | 'õ' | 'ô' => b'o',
        'Ó' | 'Õ' | 'Ô' => b'O',
        'ú' => b'u',
        'Ú' => b'U',
        'ç' => b'c',
        'Ç' => b'C',
        c if c.is_ascii() && (c as u8) >= 32 && (c as u8) <= 126 => c as u8,
        _ => b'?',
    }
}

/// Gera um atlas 96x48 (16 colunas x 6 linhas, células de 6x8 px, glifos 5x7)
pub fn build_font_atlas() -> (u32, u32, Vec<u8>) {
    let cols = 16u32;
    let rows = 6u32;
    let cell_w = 6u32;
    let cell_h = 8u32;
    let tex_w = cols * cell_w;
    let tex_h = rows * cell_h;
    let mut pixels = vec![0u8; (tex_w * tex_h) as usize];

    for ascii in 32u8..=126u8 {
        let idx = (ascii - 32) as u32;
        let cx = (idx % cols) * cell_w;
        let cy = (idx / cols) * cell_h;
        let glyph = glyph_5x7(ascii);

        for (r, row_bits) in glyph.iter().enumerate() {
            for c in 0..5u32 {
                if (row_bits >> (4 - c)) & 1 == 1 {
                    let px = cx + c;
                    let py = cy + r as u32;
                    pixels[(py * tex_w + px) as usize] = 255;
                }
            }
        }
    }

    (tex_w, tex_h, pixels)
}

/// Fonte bitmap 5x7 minimalista para ASCII 32..=126
fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b' ' => [0, 0, 0, 0, 0, 0, 0],
        b'!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        b'+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        b'-' => [0, 0, 0, 0b11111, 0, 0, 0],
        b'.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        b',' => [0, 0, 0, 0, 0, 0b00100, 0b01000],
        b':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        b'/' => [0b00001, 0b00010, 0b00100, 0b00100, 0b01000, 0b10000, 0],
        b'(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        b')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        b'%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        b'|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        b'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        b'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        b'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        b'5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        b'6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        b'7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        b'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        b'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        b'A' | b'a' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'B' | b'b' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        b'C' | b'c' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        b'D' | b'd' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        b'E' | b'e' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        b'F' | b'f' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        b'G' | b'g' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        b'H' | b'h' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'I' | b'i' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'J' | b'j' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        b'K' | b'k' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        b'L' | b'l' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        b'M' | b'm' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        b'N' | b'n' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        b'O' | b'o' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'P' | b'p' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        b'Q' | b'q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        b'R' | b'r' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        b'S' | b's' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        b'T' | b't' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'U' | b'u' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'V' | b'v' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        b'W' | b'w' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        b'X' | b'x' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        b'Y' | b'y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        b'Z' | b'z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        _ => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0, 0b00100],
    }
}
