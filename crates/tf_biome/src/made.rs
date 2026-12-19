//! What the rules made, chunk by chunk, so a re-run changes only its own
//! output and leaves hand edits alone. Saved with the scene as
//! `biomes/made.bin`.

use std::collections::BTreeMap;
use tf_scatter::Instance;

/// Which object slot of which rule an object came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot {
    pub rule: u32,
    pub sx: i32,
    pub sz: i32,
}

/// A plant cell the rules wrote: what was there before, and what they wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadePlant {
    pub kind: u8,
    pub x: u32,
    pub z: u32,
    pub before: u8,
    pub made: u8,
}

/// A paint point the rules wrote: its weights before, and a check of the
/// weights they wrote (so a hand edit since is noticed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadePaint {
    pub x: u32,
    pub z: u32,
    pub before: Vec<u16>,
    pub made: u64,
}

/// An object the rules placed, as they placed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MadeObject {
    pub slot: Slot,
    pub object: Instance,
}

/// Everything the rules made in one chunk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkMade {
    /// Sorted by (kind, z, x).
    pub plants: Vec<MadePlant>,
    /// Paint layer names, in the order `paint` weights are kept. Layers are
    /// matched by name, so moving, adding or removing layers later still
    /// finds the rules' paint.
    pub paint_names: Vec<String>,
    /// Sorted by (z, x).
    pub paint: Vec<MadePaint>,
    pub objects: Vec<MadeObject>,
    /// Slots whose object was deleted, moved or resized by hand: the rules
    /// leave them alone. Sorted.
    pub removed: Vec<Slot>,
}

impl ChunkMade {
    pub fn is_empty(&self) -> bool {
        self.plants.is_empty()
            && self.paint.is_empty()
            && self.objects.is_empty()
            && self.removed.is_empty()
    }
}

/// The record for the whole terrain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    /// Heightmap points it was made for; a terrain of another size starts
    /// a fresh record.
    pub width: u32,
    pub depth: u32,
    pub chunks: BTreeMap<usize, ChunkMade>,
}

/// Old records of the chunks a run changed, for undo. `swap` puts them
/// back and returns the ones they replaced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MadeUndo {
    size: Option<(u32, u32)>,
    chunks: Vec<(usize, Option<ChunkMade>)>,
}

impl MadeUndo {
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty() && self.size.is_none()
    }

    pub fn swap(self, made: &mut Made) -> MadeUndo {
        let mut back = MadeUndo {
            size: self.size.map(|_| (made.width, made.depth)),
            chunks: Vec::with_capacity(self.chunks.len()),
        };
        if let Some((w, d)) = self.size {
            made.width = w;
            made.depth = d;
        }
        for (i, c) in self.chunks {
            let old = match c {
                Some(c) => made.chunks.insert(i, c),
                None => made.chunks.remove(&i),
            };
            back.chunks.push((i, old));
        }
        back
    }
}

impl Made {
    pub fn fits(&self, width: usize, depth: usize) -> bool {
        self.width as usize == width && self.depth as usize == depth
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Start over for a terrain of this size, if it is another size.
    /// Returns the undo record when it changed anything.
    pub fn fit_to(&mut self, width: usize, depth: usize) -> Option<MadeUndo> {
        if self.fits(width, depth) {
            return None;
        }
        let undo = MadeUndo {
            size: Some((self.width, self.depth)),
            chunks: std::mem::take(&mut self.chunks)
                .into_iter()
                .map(|(i, c)| (i, Some(c)))
                .collect(),
        };
        self.width = width as u32;
        self.depth = depth as u32;
        Some(undo)
    }

    /// Replace some chunks' records; returns their old ones for undo.
    pub(crate) fn replace(&mut self, new: Vec<(usize, ChunkMade)>) -> MadeUndo {
        let mut undo = MadeUndo::default();
        for (i, c) in new {
            let old = if c.is_empty() {
                self.chunks.remove(&i)
            } else {
                self.chunks.insert(i, c)
            };
            undo.chunks.push((i, old));
        }
        undo
    }

    /// After opening a scene, Library objects can have other numbers than
    /// when it was saved. Take each recorded object's number from the
    /// placed object with the same id, when it still stands where the
    /// rules put it.
    pub fn adopt_object_numbers(&mut self, placed: &tf_scatter::Placements) {
        for c in self.chunks.values_mut() {
            for m in &mut c.objects {
                if let Some(now) = placed.get(m.object.id)
                    && (Instance {
                        object: m.object.object,
                        ..*now
                    }) == m.object
                {
                    m.object.object = now.object;
                }
            }
        }
    }

    /// Ids of every object the rules placed.
    pub fn object_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.chunks
            .values()
            .flat_map(|c| c.objects.iter().map(|o| o.object.id))
    }

    /// Bytes for the scene file. The same record always gives the same bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(b"TFBM");
        put_u32(&mut o, 1);
        put_u32(&mut o, self.width);
        put_u32(&mut o, self.depth);
        put_u32(&mut o, self.chunks.len() as u32);
        for (&i, c) in &self.chunks {
            put_u32(&mut o, i as u32);
            put_u32(&mut o, c.plants.len() as u32);
            for p in &c.plants {
                o.push(p.kind);
                put_u32(&mut o, p.x);
                put_u32(&mut o, p.z);
                o.push(p.before);
                o.push(p.made);
            }
            put_u32(&mut o, c.paint_names.len() as u32);
            for n in &c.paint_names {
                put_u32(&mut o, n.len() as u32);
                o.extend_from_slice(n.as_bytes());
            }
            put_u32(&mut o, c.paint.len() as u32);
            for p in &c.paint {
                put_u32(&mut o, p.x);
                put_u32(&mut o, p.z);
                put_u32(&mut o, p.before.len() as u32);
                for &w in &p.before {
                    o.extend_from_slice(&w.to_le_bytes());
                }
                o.extend_from_slice(&p.made.to_le_bytes());
            }
            put_u32(&mut o, c.objects.len() as u32);
            for m in &c.objects {
                put_slot(&mut o, m.slot);
                let b = &m.object;
                o.extend_from_slice(&b.id.to_le_bytes());
                put_u32(&mut o, b.object);
                for v in [b.x, b.z, b.sink, b.yaw, b.follow_slope, b.scale] {
                    o.extend_from_slice(&v.to_le_bytes());
                }
            }
            put_u32(&mut o, c.removed.len() as u32);
            for &s in &c.removed {
                put_slot(&mut o, s);
            }
        }
        o
    }

    /// Read bytes written by [`Made::to_bytes`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Made, String> {
        let mut r = Reader { b: bytes, at: 0 };
        if r.take(4)? != b"TFBM" {
            return Err("not a biome record".into());
        }
        let version = r.u32()?;
        if version != 1 {
            return Err(format!(
                "biome record version {version} is newer than this app"
            ));
        }
        let mut made = Made {
            width: r.u32()?,
            depth: r.u32()?,
            chunks: BTreeMap::new(),
        };
        for _ in 0..r.u32()? {
            let i = r.u32()? as usize;
            let mut c = ChunkMade::default();
            for _ in 0..r.u32()? {
                c.plants.push(MadePlant {
                    kind: r.u8()?,
                    x: r.u32()?,
                    z: r.u32()?,
                    before: r.u8()?,
                    made: r.u8()?,
                });
            }
            for _ in 0..r.u32()? {
                let n = r.u32()? as usize;
                let name = std::str::from_utf8(r.take(n)?).map_err(|_| {
                    "a paint layer name in the biome record is not text".to_string()
                })?;
                c.paint_names.push(name.to_string());
            }
            for _ in 0..r.u32()? {
                let (x, z) = (r.u32()?, r.u32()?);
                let n = r.u32()? as usize;
                let mut before = Vec::with_capacity(n.min(64));
                for _ in 0..n {
                    before.push(u16::from_le_bytes(r.take(2)?.try_into().unwrap()));
                }
                let made = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
                c.paint.push(MadePaint { x, z, before, made });
            }
            for _ in 0..r.u32()? {
                let slot = r.slot()?;
                let id = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
                let object = r.u32()?;
                let mut v = [0f32; 6];
                for x in &mut v {
                    *x = r.f32()?;
                }
                c.objects.push(MadeObject {
                    slot,
                    object: Instance {
                        id,
                        object,
                        x: v[0],
                        z: v[1],
                        sink: v[2],
                        yaw: v[3],
                        follow_slope: v[4],
                        scale: v[5],
                    },
                });
            }
            for _ in 0..r.u32()? {
                c.removed.push(r.slot()?);
            }
            made.chunks.insert(i, c);
        }
        if r.at != bytes.len() {
            return Err("biome record has extra bytes".into());
        }
        Ok(made)
    }
}

fn put_u32(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}

fn put_slot(o: &mut Vec<u8>, s: Slot) {
    put_u32(o, s.rule);
    o.extend_from_slice(&s.sx.to_le_bytes());
    o.extend_from_slice(&s.sz.to_le_bytes());
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len());
        let end = end.ok_or_else(|| "biome record is cut short".to_string())?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn slot(&mut self) -> Result<Slot, String> {
        Ok(Slot {
            rule: self.u32()?,
            sx: i32::from_le_bytes(self.take(4)?.try_into().unwrap()),
            sz: i32::from_le_bytes(self.take(4)?.try_into().unwrap()),
        })
    }
}

/// A check of a paint point's weights (FNV-1a 64).
pub(crate) fn weights_check(w: &[u16]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for v in w {
        for b in v.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_comes_back_from_bytes() {
        let mut made = Made {
            width: 129,
            depth: 129,
            ..Default::default()
        };
        let slot = Slot {
            rule: 3,
            sx: -2,
            sz: 7,
        };
        made.chunks.insert(
            2,
            ChunkMade {
                plants: vec![MadePlant {
                    kind: 5,
                    x: 70,
                    z: 3,
                    before: 0,
                    made: 200,
                }],
                paint_names: ["Grass", "Dirt", "Rock", "Sand"].map(String::from).to_vec(),
                paint: vec![MadePaint {
                    x: 65,
                    z: 1,
                    before: vec![65535, 0, 0, 0],
                    made: 42,
                }],
                objects: vec![MadeObject {
                    slot,
                    object: Instance {
                        id: 9,
                        object: 2,
                        x: 70.5,
                        z: 3.25,
                        sink: 0.1,
                        yaw: 1.0,
                        follow_slope: 0.5,
                        scale: 1.1,
                    },
                }],
                removed: vec![Slot { sx: 1, ..slot }],
            },
        );
        let bytes = made.to_bytes();
        assert_eq!(Made::from_bytes(&bytes).unwrap(), made);
        assert_eq!(bytes, made.to_bytes());
        assert!(Made::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn undo_puts_chunk_records_back() {
        let mut made = Made::default();
        made.fit_to(65, 65);
        let mut c = ChunkMade::default();
        c.removed.push(Slot {
            rule: 1,
            sx: 0,
            sz: 0,
        });
        let undo = made.replace(vec![(0, c.clone())]);
        assert_eq!(made.chunks.get(&0), Some(&c));
        let redo = undo.swap(&mut made);
        assert!(made.chunks.is_empty());
        redo.swap(&mut made);
        assert_eq!(made.chunks.get(&0), Some(&c));
    }
}
