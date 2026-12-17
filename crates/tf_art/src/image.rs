//! A picture held in linear light with premultiplied alpha, so that
//! shrinking, blurring and stacking layers blend colours correctly.

/// sRGB byte (0..255) to linear light (0..1).
pub fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light (0..1) to an sRGB byte.
pub fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

/// `width` x `height` pixels, rows from the top. Each pixel is
/// (r, g, b, a) in linear light with the colour already multiplied by a.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
}

impl Image {
    /// A fully see-through picture.
    pub fn clear(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0.0; 4]; (width as usize) * (height as usize)],
        }
    }

    /// From straight-alpha sRGB bytes, as a render is read back.
    pub fn from_srgba8(width: u32, height: u32, rgba: &[u8]) -> Self {
        assert_eq!(rgba.len(), (width as usize) * (height as usize) * 4);
        let pixels = rgba
            .chunks_exact(4)
            .map(|p| {
                let a = p[3] as f32 / 255.0;
                [
                    srgb_to_linear(p[0]) * a,
                    srgb_to_linear(p[1]) * a,
                    srgb_to_linear(p[2]) * a,
                    a,
                ]
            })
            .collect();
        Self {
            width,
            height,
            pixels,
        }
    }

    /// To straight-alpha sRGB bytes, as a PNG stores them.
    pub fn to_srgba8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for p in &self.pixels {
            let a = p[3].clamp(0.0, 1.0);
            let un = |c: f32| if a > 0.0 { c / a } else { 0.0 };
            out.extend_from_slice(&[
                linear_to_srgb(un(p[0])),
                linear_to_srgb(un(p[1])),
                linear_to_srgb(un(p[2])),
                (a * 255.0 + 0.5) as u8,
            ]);
        }
        out
    }

    pub fn get(&self, x: u32, y: u32) -> [f32; 4] {
        self.pixels[(y * self.width + x) as usize]
    }

    /// Shrink by a whole `factor`, averaging each `factor` x `factor` block.
    /// Rendering big and shrinking ("supersampling") smooths jagged edges.
    pub fn downsample(&self, factor: u32) -> Image {
        let factor = factor.max(1);
        if factor == 1 {
            return self.clone();
        }
        let (w, h) = (self.width / factor, self.height / factor);
        let scale = 1.0 / (factor * factor) as f32;
        let mut out = Image::clear(w, h);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 4];
                for sy in 0..factor {
                    let row = ((y * factor + sy) * self.width) as usize;
                    for sx in 0..factor {
                        let p = self.pixels[row + (x * factor + sx) as usize];
                        for i in 0..4 {
                            sum[i] += p[i];
                        }
                    }
                }
                out.pixels[(y * w + x) as usize] = sum.map(|v| v * scale);
            }
        }
        out
    }

    /// Put `top` over this picture (both premultiplied), in place.
    pub fn place_under(&mut self, top: &Image) {
        assert_eq!((self.width, self.height), (top.width, top.height));
        for (b, t) in self.pixels.iter_mut().zip(&top.pixels) {
            let keep = 1.0 - t[3];
            for i in 0..4 {
                b[i] = t[i] + b[i] * keep;
            }
        }
    }

    /// Copy `other` into this picture with its top left corner at (x, y).
    pub fn paste(&mut self, other: &Image, x: u32, y: u32) {
        for row in 0..other.height {
            let ty = y + row;
            if ty >= self.height {
                break;
            }
            for col in 0..other.width {
                let tx = x + col;
                if tx >= self.width {
                    break;
                }
                self.pixels[(ty * self.width + tx) as usize] = other.get(col, row);
            }
        }
    }

    /// The smallest box holding every pixel with any alpha, as
    /// (left, top, right, bottom) with right and bottom past the end.
    pub fn used_area(&self) -> Option<(u32, u32, u32, u32)> {
        let mut area: Option<(u32, u32, u32, u32)> = None;
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y)[3] > 0.0 {
                    area = Some(match area {
                        None => (x, y, x + 1, y + 1),
                        Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
                    });
                }
            }
        }
        area
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_round_trips() {
        for c in 0..=255u8 {
            assert_eq!(linear_to_srgb(srgb_to_linear(c)), c);
        }
    }

    #[test]
    fn bytes_round_trip_including_half_alpha() {
        let bytes = [200, 100, 50, 255, 0, 0, 0, 0, 255, 255, 255, 128];
        let img = Image::from_srgba8(3, 1, &bytes);
        assert_eq!(img.to_srgba8(), bytes);
    }

    #[test]
    fn downsample_averages_in_linear_light() {
        // Half white, half see-through: half-covered white, not grey.
        let mut img = Image::clear(2, 2);
        img.pixels[0] = [1.0; 4];
        img.pixels[3] = [1.0; 4];
        let small = img.downsample(2);
        assert_eq!((small.width, small.height), (1, 1));
        let px = small.to_srgba8();
        assert_eq!(px, [255, 255, 255, 128]);
    }

    #[test]
    fn layers_stack_and_paste() {
        let mut base = Image::clear(2, 1);
        base.pixels = vec![[0.0, 0.0, 1.0, 1.0]; 2];
        let mut top = Image::clear(2, 1);
        top.pixels[0] = [0.5, 0.0, 0.0, 0.5];
        base.place_under(&top);
        assert_eq!(base.pixels[0], [0.5, 0.0, 0.5, 1.0]);
        assert_eq!(base.pixels[1], [0.0, 0.0, 1.0, 1.0]);

        let mut sheet = Image::clear(4, 4);
        sheet.paste(&base, 3, 3);
        assert_eq!(sheet.get(3, 3), [0.5, 0.0, 0.5, 1.0]);
        assert_eq!(sheet.used_area(), Some((3, 3, 4, 4)));
        assert_eq!(Image::clear(3, 3).used_area(), None);
    }
}
