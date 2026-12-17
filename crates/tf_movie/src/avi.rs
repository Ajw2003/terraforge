//! A small motion-JPEG AVI writer: every frame is a JPEG picture. Plays in
//! VLC, Windows Media Player, DaVinci Resolve, Premiere and ffmpeg, and
//! needs nothing installed.
//!
//! Plain AVI 1.0 (RIFF), so one file holds up to about 1 GB. Longer renders
//! are refused with a clear message rather than writing a broken file.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const QUALITY: u8 = 92;
/// AVI 1.0 offsets are 32-bit; stay well under so the file stays valid.
const MAX_BYTES: u64 = 1_000_000_000;

pub struct AviWriter {
    out: BufWriter<File>,
    path: PathBuf,
    width: u32,
    height: u32,
    fps: u32,
    /// (offset from the "movi" tag, size) per frame.
    index: Vec<(u32, u32)>,
    movi_start: u64,
    largest: u32,
}

fn tag(out: &mut impl Write, t: &[u8; 4]) -> io::Result<()> {
    out.write_all(t)
}

fn u32le(out: &mut impl Write, v: u32) -> io::Result<()> {
    out.write_all(&v.to_le_bytes())
}

fn u16le(out: &mut impl Write, v: u16) -> io::Result<()> {
    out.write_all(&v.to_le_bytes())
}

// Byte positions of the numbers filled in when the file is finished.
const RIFF_SIZE_AT: u64 = 4;
const AVIH_FRAMES_AT: u64 = 48;
const AVIH_BUFFER_AT: u64 = 60;
const STRH_LENGTH_AT: u64 = 140;
const STRH_BUFFER_AT: u64 = 144;
const MOVI_SIZE_AT: u64 = 216;
const HEADER_LEN: u64 = 224;

impl AviWriter {
    pub fn create(path: &Path, width: u32, height: u32, fps: u32) -> io::Result<Self> {
        let mut out = BufWriter::new(File::create(path)?);
        let fps = fps.max(1);
        let o = &mut out;
        tag(o, b"RIFF")?;
        u32le(o, 0)?; // RIFF size, filled in at the end
        tag(o, b"AVI ")?;
        tag(o, b"LIST")?;
        u32le(o, 4 + 8 + 56 + 8 + 4 + 8 + 56 + 8 + 40)?; // hdrl size = 192
        tag(o, b"hdrl")?;
        tag(o, b"avih")?;
        u32le(o, 56)?;
        u32le(o, 1_000_000 / fps)?; // microseconds per frame
        u32le(o, 0)?; // max bytes per second
        u32le(o, 0)?; // padding granularity
        u32le(o, 0x10)?; // has index
        u32le(o, 0)?; // total frames (at 48)
        u32le(o, 0)?; // initial frames
        u32le(o, 1)?; // streams
        u32le(o, 0)?; // suggested buffer size (at 60)
        u32le(o, width)?;
        u32le(o, height)?;
        for _ in 0..4 {
            u32le(o, 0)?;
        }
        tag(o, b"LIST")?;
        u32le(o, 4 + 8 + 56 + 8 + 40)?; // strl size = 116
        tag(o, b"strl")?;
        tag(o, b"strh")?;
        u32le(o, 56)?;
        tag(o, b"vids")?;
        tag(o, b"MJPG")?;
        u32le(o, 0)?; // flags
        u16le(o, 0)?; // priority
        u16le(o, 0)?; // language
        u32le(o, 0)?; // initial frames
        u32le(o, 1)?; // scale
        u32le(o, fps)?; // rate: fps = rate / scale
        u32le(o, 0)?; // start
        u32le(o, 0)?; // length in frames (at 140)
        u32le(o, 0)?; // suggested buffer size (at 144)
        u32le(o, u32::MAX)?; // quality: default
        u32le(o, 0)?; // sample size
        u16le(o, 0)?;
        u16le(o, 0)?;
        u16le(o, width.min(u16::MAX as u32) as u16)?;
        u16le(o, height.min(u16::MAX as u32) as u16)?;
        tag(o, b"strf")?;
        u32le(o, 40)?;
        u32le(o, 40)?; // BITMAPINFOHEADER size
        u32le(o, width)?;
        u32le(o, height)?;
        u16le(o, 1)?; // planes
        u16le(o, 24)?; // bits per pixel
        tag(o, b"MJPG")?;
        u32le(o, width * height * 3)?;
        for _ in 0..4 {
            u32le(o, 0)?;
        }
        tag(o, b"LIST")?;
        u32le(o, 0)?; // movi size (at 216)
        tag(o, b"movi")?;
        debug_assert_eq!(out.stream_position()?, HEADER_LEN);
        Ok(Self {
            out,
            path: path.to_path_buf(),
            width,
            height,
            fps,
            index: Vec::new(),
            movi_start: HEADER_LEN - 4,
            largest: 0,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    pub fn add_frame(&mut self, rgba: &[u8]) -> io::Result<()> {
        let mut jpeg = Vec::new();
        let enc = jpeg_encoder::Encoder::new(&mut jpeg, QUALITY);
        enc.encode(
            rgba,
            self.width.min(u16::MAX as u32) as u16,
            self.height.min(u16::MAX as u32) as u16,
            jpeg_encoder::ColorType::Rgba,
        )
        .map_err(io::Error::other)?;
        let pos = self.out.stream_position()?;
        if pos + jpeg.len() as u64 + 16 * (self.index.len() as u64 + 1) > MAX_BYTES {
            return Err(io::Error::other(
                "this video is too long for the built-in AVI writer (over 1 GB). Pick Video (.mp4) or Image sequence",
            ));
        }
        let size = jpeg.len() as u32;
        self.index.push(((pos - self.movi_start) as u32, size));
        self.largest = self.largest.max(size);
        tag(&mut self.out, b"00dc")?;
        u32le(&mut self.out, size)?;
        self.out.write_all(&jpeg)?;
        if size % 2 == 1 {
            self.out.write_all(&[0])?;
        }
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<PathBuf> {
        let movi_end = self.out.stream_position()?;
        tag(&mut self.out, b"idx1")?;
        u32le(&mut self.out, self.index.len() as u32 * 16)?;
        for &(offset, size) in &self.index {
            tag(&mut self.out, b"00dc")?;
            u32le(&mut self.out, 0x10)?; // key frame
            u32le(&mut self.out, offset)?;
            u32le(&mut self.out, size)?;
        }
        let end = self.out.stream_position()?;
        let frames = self.index.len() as u32;
        let buffer = self.largest + 8;
        for (at, v) in [
            (RIFF_SIZE_AT, (end - 8) as u32),
            (AVIH_FRAMES_AT, frames),
            (AVIH_BUFFER_AT, buffer),
            (STRH_LENGTH_AT, frames),
            (STRH_BUFFER_AT, buffer),
            (MOVI_SIZE_AT, (movi_end - (MOVI_SIZE_AT + 4)) as u32),
        ] {
            self.out.seek(SeekFrom::Start(at))?;
            u32le(&mut self.out, v)?;
        }
        self.out.flush()?;
        Ok(self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u32(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn writes_a_valid_riff_with_index() {
        let path = std::env::temp_dir().join(format!("tf_movie_avi_{}.avi", std::process::id()));
        let (w, h) = (16u32, 8u32);
        let mut avi = AviWriter::create(&path, w, h, 25).unwrap();
        let frame: Vec<u8> = (0..w * h * 4).map(|i| (i % 255) as u8).collect();
        for _ in 0..3 {
            avi.add_frame(&frame).unwrap();
        }
        avi.finish().unwrap();
        let b = std::fs::read(&path).unwrap();
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(read_u32(&b, 4) as usize, b.len() - 8);
        assert_eq!(&b[8..12], b"AVI ");
        assert_eq!(&b[12..16], b"LIST");
        assert_eq!(read_u32(&b, 16), 192);
        assert_eq!(&b[100..104], b"strh");
        assert_eq!(&b[108..112], b"vids");
        assert_eq!(&b[HEADER_LEN as usize - 4..HEADER_LEN as usize], b"movi");
        assert_eq!(read_u32(&b, AVIH_FRAMES_AT as usize), 3);
        assert_eq!(read_u32(&b, STRH_LENGTH_AT as usize), 3);
        assert_eq!(read_u32(&b, 32), 40_000, "25 fps");
        // The index points at each frame, and each frame is a JPEG.
        let movi_tag = HEADER_LEN as usize - 4;
        let idx = movi_tag + 4 + read_u32(&b, MOVI_SIZE_AT as usize) as usize - 4;
        assert_eq!(&b[idx..idx + 4], b"idx1");
        for k in 0..3 {
            let e = idx + 8 + k * 16;
            let off = read_u32(&b, e + 8) as usize;
            assert_eq!(&b[movi_tag + off..movi_tag + off + 4], b"00dc");
            assert_eq!(&b[movi_tag + off + 8..movi_tag + off + 10], [0xFF, 0xD8]);
        }
        let _ = std::fs::remove_file(path);
    }
}
