//! Writes rendered frames to disk: an image sequence, or a video.
//!
//! - [`Format::Images`]: one PNG per frame (`name_0000.png`...). Lossless;
//!   every video editor and Unity can read it.
//! - [`Format::Mp4`]: H.264 video through `ffmpeg`, if it is installed.
//! - [`Format::Avi`]: a motion-JPEG video written by TerraForge itself, so it
//!   works with nothing installed. Bigger files than MP4.
//!
//! Frames come in as RGBA bytes, 8 bits per channel, rows top to bottom.

mod avi;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub use avi::AviWriter;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Mp4,
    Avi,
    Images,
}

impl Format {
    pub const ALL: [Format; 3] = [Self::Mp4, Self::Avi, Self::Images];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "Video (.mp4)",
            Self::Avi => "Video (.avi)",
            Self::Images => "Image sequence (.png)",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Mp4 => {
                "Small, sharp video that plays almost everywhere. Needs the free program ffmpeg."
            }
            Self::Avi => {
                "Video that TerraForge writes by itself, nothing to install. Files are bigger than MP4."
            }
            Self::Images => {
                "One PNG picture per frame, with no quality loss. Best for editing in other programs."
            }
        }
    }

    /// File name ending, or None for a folder of images.
    pub fn extension(self) -> Option<&'static str> {
        match self {
            Self::Mp4 => Some("mp4"),
            Self::Avi => Some("avi"),
            Self::Images => None,
        }
    }
}

/// Where `ffmpeg` is, if it can be found: next to TerraForge, on the PATH,
/// or on a Mac in Homebrew's folders.
pub fn find_ffmpeg() -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(exe)));
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(exe));
    // A Mac app opened from Finder does not get Homebrew's folders on its
    // PATH, so look there too.
    let homebrew = ["/opt/homebrew/bin", "/usr/local/bin"]
        .into_iter()
        .filter(|_| cfg!(target_os = "macos"))
        .map(|d| Path::new(d).join(exe));
    beside
        .into_iter()
        .chain(on_path)
        .chain(homebrew)
        .find(|p| p.is_file())
}

/// Round down to an even number of pixels (at least 2). H.264 needs it.
pub fn even(n: u32) -> u32 {
    (n & !1).max(2)
}

enum Sink {
    Images {
        dir: PathBuf,
        stem: String,
        next: u32,
    },
    Avi(AviWriter),
    Ffmpeg {
        child: Child,
        path: PathBuf,
    },
}

/// A movie being written, one frame at a time.
pub struct MovieWriter {
    sink: Sink,
    width: u32,
    height: u32,
    frames: u32,
}

impl MovieWriter {
    /// Start writing. For a video, `path` is the file; for images it is the
    /// folder, and the files are named after the folder.
    pub fn create(
        format: Format,
        path: &Path,
        width: u32,
        height: u32,
        fps: u32,
    ) -> io::Result<Self> {
        Self::create_with_sound(format, path, width, height, fps, None)
    }

    /// As [`MovieWriter::create`], with a WAV file of sound for an MP4
    /// (AAC, cut to the length of the pictures). The WAV must start at the
    /// first frame and exist before this is called. Other formats ignore it;
    /// the caller writes the WAV beside them instead.
    pub fn create_with_sound(
        format: Format,
        path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        sound: Option<&Path>,
    ) -> io::Result<Self> {
        let sink = match format {
            Format::Images => {
                std::fs::create_dir_all(path)?;
                let stem = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "frame".into());
                Sink::Images {
                    dir: path.to_path_buf(),
                    stem,
                    next: 0,
                }
            }
            Format::Avi => {
                make_parent(path)?;
                Sink::Avi(AviWriter::create(path, width, height, fps)?)
            }
            Format::Mp4 => {
                make_parent(path)?;
                let ffmpeg = find_ffmpeg().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::NotFound,
                        "ffmpeg is not installed, so MP4 cannot be made. Pick Video (.avi) or Image sequence instead",
                    )
                })?;
                if !width.is_multiple_of(2) || !height.is_multiple_of(2) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "MP4 needs an even width and height",
                    ));
                }
                let mut cmd = Command::new(ffmpeg);
                cmd.args([
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgba",
                    "-s",
                ])
                .arg(format!("{width}x{height}"))
                .args(["-r", &fps.to_string(), "-i", "-"]);
                if let Some(wav) = sound {
                    cmd.arg("-i")
                        .arg(wav)
                        .args(["-map", "0:v:0", "-map", "1:a:0"]);
                }
                cmd.args([
                    "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p",
                ]);
                if sound.is_some() {
                    // Picture and sound share one clock; -shortest stops at
                    // the last picture if the sound runs longer.
                    cmd.args(["-c:a", "aac", "-b:a", "192k", "-shortest"]);
                }
                cmd.args(["-movflags", "+faststart"])
                    .arg(path)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                Sink::Ffmpeg {
                    child: cmd.spawn()?,
                    path: path.to_path_buf(),
                }
            }
        };
        Ok(Self {
            sink,
            width,
            height,
            frames: 0,
        })
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// Add the next frame: `width * height * 4` bytes of RGBA.
    pub fn add_frame(&mut self, rgba: &[u8]) -> io::Result<()> {
        let want = self.width as usize * self.height as usize * 4;
        if rgba.len() != want {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "frame is the wrong size",
            ));
        }
        match &mut self.sink {
            Sink::Images { dir, stem, next } => {
                let file = dir.join(format!("{stem}_{next:04}.png"));
                write_png(&file, self.width, self.height, rgba)?;
                *next += 1;
            }
            Sink::Avi(avi) => avi.add_frame(rgba)?,
            Sink::Ffmpeg { child, .. } => {
                let stdin = child
                    .stdin
                    .as_mut()
                    .ok_or_else(|| io::Error::other("ffmpeg closed its input"))?;
                stdin.write_all(rgba)?;
            }
        }
        self.frames += 1;
        Ok(())
    }

    /// Close the file. Returns where the movie is.
    pub fn finish(self) -> io::Result<PathBuf> {
        match self.sink {
            Sink::Images { dir, .. } => Ok(dir),
            Sink::Avi(avi) => avi.finish(),
            Sink::Ffmpeg { mut child, path } => {
                drop(child.stdin.take());
                let out = child.wait_with_output()?;
                if out.status.success() {
                    Ok(path)
                } else {
                    let err = String::from_utf8_lossy(&out.stderr);
                    let line = err
                        .lines()
                        .last()
                        .unwrap_or("unknown error")
                        .trim()
                        .to_string();
                    Err(io::Error::other(format!(
                        "ffmpeg could not make the video: {line}"
                    )))
                }
            }
        }
    }

    /// Stop early and remove what was written so far (a video file; image
    /// folders are kept, since every finished picture is usable).
    pub fn cancel(self) {
        match self.sink {
            Sink::Images { .. } => {}
            Sink::Avi(avi) => {
                let path = avi.path().to_path_buf();
                drop(avi);
                let _ = std::fs::remove_file(path);
            }
            Sink::Ffmpeg { mut child, path } => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

fn make_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => std::fs::create_dir_all(p),
        _ => Ok(()),
    }
}

/// Write one RGBA picture as a PNG file (alpha dropped: frames are opaque).
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, width, height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut w = enc.write_header().map_err(io::Error::other)?;
    let rgb: Vec<u8> = rgba
        .chunks_exact(4)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    w.write_image_data(&rgb).map_err(io::Error::other)?;
    w.finish().map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, shade: u8) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| [shade, (i % 251) as u8, 40, 255])
            .collect()
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tf_movie_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_file(&d);
        d
    }

    #[test]
    fn image_sequence_writes_numbered_pngs() {
        let dir = temp("seq").join("shot");
        let mut m = MovieWriter::create(Format::Images, &dir, 8, 6, 24).unwrap();
        for i in 0..3 {
            m.add_frame(&frame(8, 6, i * 40)).unwrap();
        }
        assert_eq!(m.finish().unwrap(), dir);
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["shot_0000.png", "shot_0001.png", "shot_0002.png"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn wrong_frame_size_is_refused() {
        let dir = temp("bad");
        let mut m = MovieWriter::create(Format::Images, &dir, 4, 4, 24).unwrap();
        assert!(m.add_frame(&[0; 10]).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn even_rounds_down() {
        assert_eq!(
            (even(1921), even(1080), even(1), even(0)),
            (1920, 1080, 2, 2)
        );
    }

    #[test]
    fn mp4_through_ffmpeg_when_installed() {
        if find_ffmpeg().is_none() {
            eprintln!("ffmpeg not installed; skipping");
            return;
        }
        let path = temp("clip.mp4");
        let mut m = MovieWriter::create(Format::Mp4, &path, 64, 32, 24).unwrap();
        for i in 0..12 {
            m.add_frame(&frame(64, 32, i * 20)).unwrap();
        }
        let out = m.finish().unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.len() > 100);
        assert_eq!(&bytes[4..8], b"ftyp", "an MP4 file");
        let _ = std::fs::remove_file(out);
    }

    /// A WAV of `seconds` of a quiet tone, 16-bit mono at 48 kHz.
    fn tone_wav(path: &Path, seconds: f32) {
        let n = (seconds * 48_000.0) as u32;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&48_000u32.to_le_bytes());
        b.extend_from_slice(&96_000u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        for i in 0..n {
            let v = ((i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16;
            b.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn mp4_carries_sound_when_given() {
        if find_ffmpeg().is_none() {
            eprintln!("ffmpeg not installed; skipping");
            return;
        }
        let wav = temp("sound.wav");
        // Longer than the pictures: the movie still ends with them.
        tone_wav(&wav, 2.0);
        let path = temp("with_sound.mp4");
        let mut m =
            MovieWriter::create_with_sound(Format::Mp4, &path, 64, 32, 24, Some(&wav)).unwrap();
        for i in 0..24 {
            m.add_frame(&frame(64, 32, i * 10)).unwrap();
        }
        let out = m.finish().unwrap();
        let bytes = std::fs::read(&out).unwrap();
        // An AAC sound track's sample entry is called mp4a.
        assert!(bytes.windows(4).any(|w| w == b"mp4a"), "no sound track");
        let _ = std::fs::remove_file(out);
        let _ = std::fs::remove_file(wav);
    }
}
