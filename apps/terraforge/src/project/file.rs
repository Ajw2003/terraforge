//! The `.tfscene` file: a list of named entries, each a run of bytes.
//!
//! Layout (all numbers little-endian):
//!
//! ```text
//! "TERRAFORGE-SCENE"            16 bytes
//! format                        u32 (FORMAT)
//! entry count                   u32
//! for each entry:
//!     name length               u32
//!     name                      UTF-8, such as "terrain/heights.bin"
//!     data length               u64
//!     data check                u64 (FNV-1a of the data)
//!     data
//! ```
//!
//! The part of a name before the first `/` is the section that wrote it
//! (see `sections.rs`). A reader skips sections it does not know, and the
//! editor keeps them so that saving again does not lose them.

use std::collections::BTreeMap;
use std::path::Path;

pub const MAGIC: &[u8; 16] = b"TERRAFORGE-SCENE";
/// Raise only when the layout above changes. Sections keep their own versions.
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneFile {
    pub entries: BTreeMap<String, Vec<u8>>,
}

impl SceneFile {
    pub fn put(&mut self, name: impl Into<String>, data: Vec<u8>) {
        self.entries.insert(name.into(), data);
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.entries.get(name).map(Vec::as_slice)
    }

    /// Entries written by `section`, without the `section/` start.
    pub fn section(&self, section: &str) -> impl Iterator<Item = (&str, &[u8])> {
        let prefix = format!("{section}/");
        self.entries.iter().filter_map(move |(k, v)| {
            k.strip_prefix(prefix.as_str())
                .map(|rest| (rest, v.as_slice()))
        })
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.section(section).next().is_some()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let size: usize = self
            .entries
            .iter()
            .map(|(k, v)| 20 + k.len() + v.len())
            .sum();
        let mut out = Vec::with_capacity(24 + size);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for (name, data) in &self.entries {
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&(data.len() as u64).to_le_bytes());
            out.extend_from_slice(&check(data).to_le_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    /// Read a whole file. Any damage is found here, before the scene is
    /// touched, so a bad file never leaves a half-opened scene.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(MAGIC.len()).ok() != Some(MAGIC.as_slice()) {
            return Err("it is not a TerraForge scene file".into());
        }
        let format = r.u32()?;
        if format > FORMAT {
            return Err(format!(
                "it was saved by a newer TerraForge (file format {format}). Update TerraForge to open it"
            ));
        }
        let count = r.u32()?;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let name_len = r.u32()? as usize;
            let name = std::str::from_utf8(r.take(name_len)?)
                .map_err(|_| "a part has a broken name".to_string())?
                .to_string();
            let len = usize::try_from(r.u64()?).map_err(|_| "a part is too big".to_string())?;
            let sum = r.u64()?;
            let data = r.take(len)?;
            if check(data) != sum {
                return Err(format!("the part {name} is damaged"));
            }
            entries.insert(name, data.to_vec());
        }
        if r.at != bytes.len() {
            return Err("it has extra bytes at the end".into());
        }
        Ok(Self { entries })
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Self::from_bytes(&bytes)
    }

    /// Write to a file next to `path` first, then put it in place, so a
    /// crash in the middle never leaves half a file where the scene was.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".saving");
        let tmp = std::path::PathBuf::from(tmp);
        std::fs::write(&tmp, self.to_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }
}

/// FNV-1a, 64 bits: enough to notice a damaged or cut-off file.
fn check(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or("it is cut off (the file ends too early)")?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SceneFile {
        let mut f = SceneFile::default();
        f.put("terrain/heights.bin", vec![1, 2, 3, 4]);
        f.put("weather/weather.json", b"{}".to_vec());
        f.put("empty/nothing", Vec::new());
        f
    }

    #[test]
    fn bytes_round_trip() {
        let f = sample();
        assert_eq!(SceneFile::from_bytes(&f.to_bytes()).unwrap(), f);
        let names: Vec<&str> = f.section("terrain").map(|(n, _)| n).collect();
        assert_eq!(names, ["heights.bin"]);
        assert!(f.has_section("weather"));
        assert!(!f.has_section("water"));
    }

    #[test]
    fn damage_is_found_before_anything_is_used() {
        let bytes = sample().to_bytes();
        assert!(SceneFile::from_bytes(b"hello").is_err());
        assert!(SceneFile::from_bytes(&bytes[..bytes.len() - 1]).is_err());
        let mut flipped = bytes.clone();
        let last = flipped.len() - 3;
        flipped[last] ^= 0xFF;
        let e = SceneFile::from_bytes(&flipped).unwrap_err();
        assert!(e.contains("damaged"), "{e}");
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(SceneFile::from_bytes(&longer).is_err());
        let mut newer = bytes;
        newer[16] = 99;
        assert!(SceneFile::from_bytes(&newer).unwrap_err().contains("newer"));
    }

    #[test]
    fn writing_replaces_the_file_in_one_step() {
        let dir = std::env::temp_dir().join(format!("tf_scenefile_{}", std::process::id()));
        let path = dir.join("a.tfscene");
        sample().write(&path).unwrap();
        let mut f2 = sample();
        f2.put("terrain/heights.bin", vec![9; 10]);
        f2.write(&path).unwrap();
        assert_eq!(SceneFile::read(&path).unwrap(), f2);
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(left.len(), 1, "no .saving file left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
