//! The surface properties a layer can paint (Substance Painter calls them
//! channels).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Channel {
    /// Colour of the surface (albedo).
    BaseColour,
    /// 0 is shiny like glass, 1 is dull like chalk.
    Roughness,
    /// 0 is paint, wood or stone; 1 is bare metal.
    Metallic,
    /// Bumps: above 0.5 sticks out, below sinks in. Becomes the normal map.
    Height,
    /// Surface direction detail from fills (a texture's normal map).
    Normal,
    /// Light the surface gives off by itself.
    Emissive,
}

impl Channel {
    pub const ALL: [Channel; 6] = [
        Channel::BaseColour,
        Channel::Roughness,
        Channel::Metallic,
        Channel::Height,
        Channel::Normal,
        Channel::Emissive,
    ];

    /// The ones a brush paints values into (normals come from height).
    pub const PAINTABLE: [Channel; 5] = [
        Channel::BaseColour,
        Channel::Roughness,
        Channel::Metallic,
        Channel::Height,
        Channel::Emissive,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Channel::BaseColour => "Base colour",
            Channel::Roughness => "Roughness",
            Channel::Metallic => "Metallic",
            Channel::Height => "Height",
            Channel::Normal => "Normal",
            Channel::Emissive => "Glow (emissive)",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Channel::BaseColour => "The colour of the surface, without light or shade.",
            Channel::Roughness => {
                "How dull the surface is: 0 is shiny like glass, 1 is dull like chalk."
            }
            Channel::Metallic => "0 is paint, wood or stone; 1 is bare metal.",
            Channel::Height => {
                "Small bumps and dents: above the middle sticks out, below sinks in. It becomes the normal map."
            }
            Channel::Normal => {
                "Surface direction detail from a texture's normal map. Bumps you paint go in Height."
            }
            Channel::Emissive => {
                "Light the surface gives off by itself, like a lamp or glowing ink."
            }
        }
    }

    /// Three numbers (colour) or one (grey).
    pub fn is_colour(self) -> bool {
        matches!(
            self,
            Channel::BaseColour | Channel::Normal | Channel::Emissive
        )
    }

    /// Numbers per texel in a plane: the value(s) plus coverage.
    pub fn comps(self) -> usize {
        if self.is_colour() { 4 } else { 2 }
    }

    /// Kept as sRGB in planes, so dark colours keep their detail.
    pub fn srgb(self) -> bool {
        matches!(self, Channel::BaseColour | Channel::Emissive)
    }

    /// Value under every layer: what an unpainted model looks like.
    pub fn default_value(self) -> [f32; 3] {
        match self {
            Channel::BaseColour => [0.5, 0.5, 0.5],
            Channel::Roughness => [0.6; 3],
            Channel::Metallic => [0.0; 3],
            Channel::Height => [0.5; 3],
            Channel::Normal => [0.5, 0.5, 1.0],
            Channel::Emissive => [0.0; 3],
        }
    }

    /// Turn a linear value into the plane's numbers (without coverage).
    pub fn encode(self, v: [f32; 3]) -> [u8; 3] {
        let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        if self.srgb() {
            [
                q(linear_to_srgb(v[0])),
                q(linear_to_srgb(v[1])),
                q(linear_to_srgb(v[2])),
            ]
        } else {
            [q(v[0]), q(v[1]), q(v[2])]
        }
    }

    /// Read a plane's numbers back as a linear value.
    pub fn decode(self, n: &[u8]) -> [f32; 3] {
        if self.is_colour() {
            if self.srgb() {
                let lut = srgb_lut();
                [lut[n[0] as usize], lut[n[1] as usize], lut[n[2] as usize]]
            } else {
                [
                    n[0] as f32 / 255.0,
                    n[1] as f32 / 255.0,
                    n[2] as f32 / 255.0,
                ]
            }
        } else {
            [n[0] as f32 / 255.0; 3]
        }
    }
}

/// Which channels a layer works on, one switch per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelSet(pub [bool; 6]);

impl Default for ChannelSet {
    fn default() -> Self {
        Self([true; 6])
    }
}

impl ChannelSet {
    pub fn only(chs: &[Channel]) -> Self {
        let mut s = [false; 6];
        for c in chs {
            s[c.index()] = true;
        }
        Self(s)
    }

    pub fn has(&self, c: Channel) -> bool {
        self.0[c.index()]
    }

    pub fn set(&mut self, c: Channel, on: bool) {
        self.0[c.index()] = on;
    }
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.max(0.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB byte to linear, for every byte.
pub fn srgb_lut() -> &'static [f32; 256] {
    static LUT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_round_trip() {
        for c in Channel::ALL {
            let v = [0.2, 0.5, 0.9];
            let n = c.encode(v);
            let back = c.decode(&[n[0], n[1], n[2], 255]);
            let tol = if c.srgb() { 0.01 } else { 0.004 };
            assert!((back[0] - v[0]).abs() < tol, "{c:?}");
        }
        assert_eq!(Channel::Roughness.comps(), 2);
        assert_eq!(Channel::BaseColour.comps(), 4);
    }
}
