//! The phone's probe and decoders: Android's MediaExtractor (the
//! system's demuxer — MP4, MOV, 3GP, and what its libraries read) hands
//! the compressed samples to MediaCodec's decoders, H.264, HEVC, AV1 and
//! AAC among them, the ones the chip's maker ships in hardware. The
//! surface is the one the desktop's Media Foundation and FFmpeg
//! implement: `probe` reads the streams, `VideoDecoder` reads pictures
//! (seeking back to the nearest keyframe and walking forward),
//! `PacketReader` reads a video's packets, `AudioDecoder` reads sound.
//!
//! The `ndk` crate's wrappers bring MediaCodec and MediaFormat; the
//! extractor has no safe wrapper, so its C interface is declared here,
//! against the same libmediandk. Every function of it has been there
//! since Android 5, and the program's floor is Android 8.

use std::ffi::{CStr, c_char, c_void};
use std::sync::Arc;
use std::time::Duration;

use ndk::media::media_codec::{
    DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection,
};
use ndk::media::media_format::MediaFormat;

use bv_core::{
    AudioBuffer, ChannelLayout, ColorInfo, FieldOrder, FrameRate, PixelFormat, Plane, PlaneData,
    SampleRate, Tick, VideoFrame,
};

use crate::{AudioInfo, Error, Packet, Probe, Result, VideoInfo, Way};

/// The ticks a second holds, as `bv_core::Tick` keeps time.
const TICKS: i64 = 254_016_000_000;
/// µs in one `Tick`.
const TICKS_PER_MICRO: i64 = TICKS / 1_000_000;

/// MediaCodec's buffer flag for the stream's end (the encoder's
/// `mediacodec.rs` keeps the set).
const FLAG_END_OF_STREAM: u32 = 4;

/// The extractor's sample flags: this sample starts a group of pictures;
/// the stream ends here.
const EXTRACTOR_SYNC: u32 = 1;
const EXTRACTOR_EOS: u32 = 4;

/// The extractor's seek mode: the keyframe at or before the time asked.
const SEEK_PREVIOUS_SYNC: i32 = 0;

/// Java's color layouts, as decoders report their output: the two 4:2:0
/// shapes this module builds pictures from, and the ten-bit one, told as
/// not read yet.
const COLOR_PLANAR: i32 = 19;
const COLOR_SEMI_PLANAR: i32 = 21;
const COLOR_FLEXIBLE: i32 = 2_135_033_992;
const COLOR_YUV_P010: i32 = 54;

/// How many samples a probe walks at the most, and how many quiet rounds
/// a decoder gets, before it is taken for gone.
const SAMPLE_WALK_CAP: u64 = 2_000_000;
const TRIES: usize = 2_000;

// ---- the extractor's C interface ------------------------------------------

#[allow(non_camel_case_types)]
#[repr(C)]
struct AMediaExtractor {
    _private: [u8; 0],
}

#[allow(non_camel_case_types)]
#[repr(C)]
struct AMediaFormatRaw {
    _private: [u8; 0],
}

#[allow(non_camel_case_types)]
type media_status_t = i32;
#[allow(non_camel_case_types)]
type ssize_t = isize;

#[link(name = "mediandk")]
unsafe extern "C" {
    fn AMediaExtractor_new() -> *mut AMediaExtractor;
    fn AMediaExtractor_delete(extractor: *mut AMediaExtractor);
    fn AMediaExtractor_setDataSource(
        extractor: *mut AMediaExtractor,
        location: *const c_char,
    ) -> media_status_t;
    /// The descriptor way: `offset` and `length` name the file's range
    /// (off64_t is 64 bits wide here).
    fn AMediaExtractor_setDataSourceFd(
        extractor: *mut AMediaExtractor,
        fd: std::ffi::c_int,
        offset: i64,
        length: i64,
    ) -> media_status_t;
    fn AMediaExtractor_getTrackCount(extractor: *mut AMediaExtractor) -> usize;
    fn AMediaExtractor_getTrackFormat(
        extractor: *mut AMediaExtractor,
        index: usize,
    ) -> *mut AMediaFormatRaw;
    fn AMediaExtractor_selectTrack(extractor: *mut AMediaExtractor, index: usize)
    -> media_status_t;
    fn AMediaExtractor_readSampleData(
        extractor: *mut AMediaExtractor,
        buffer: *mut u8,
        capacity: usize,
    ) -> ssize_t;
    fn AMediaExtractor_advance(extractor: *mut AMediaExtractor) -> bool;
    fn AMediaExtractor_getSampleTime(extractor: *mut AMediaExtractor) -> i64;
    fn AMediaExtractor_getSampleFlags(extractor: *mut AMediaExtractor) -> u32;
    fn AMediaExtractor_seekTo(
        extractor: *mut AMediaExtractor,
        time_us: i64,
        mode: i32,
    ) -> media_status_t;

    // The formats the extractor's tracks come in are the C API's
    // AMediaFormat too, and the `ndk` crate's wrapper cannot take one
    // over, so their reads are declared here. The strings and buffers a
    // format hands out stay valid while the format lives.
    fn AMediaFormat_getInt32(
        format: *const AMediaFormatRaw,
        name: *const c_char,
        out: *mut i32,
    ) -> bool;
    fn AMediaFormat_getInt64(
        format: *const AMediaFormatRaw,
        name: *const c_char,
        out: *mut i64,
    ) -> bool;
    fn AMediaFormat_getString(
        format: *const AMediaFormatRaw,
        name: *const c_char,
        out: *mut *const c_char,
    ) -> bool;
    fn AMediaFormat_getBuffer(
        format: *const AMediaFormatRaw,
        name: *const c_char,
        out: *mut *mut c_void,
        out_size: *mut usize,
    ) -> bool;
    fn AMediaFormat_delete(format: *mut AMediaFormatRaw);
}

/// A format of the extractor's, deleted when it goes out of scope.
struct TrackFormat {
    format: *mut AMediaFormatRaw,
}

// SAFETY: the handle is used from the reader's thread alone, as Media
// Foundation's readers are.
unsafe impl Send for TrackFormat {}

impl TrackFormat {
    fn i32(&self, key: &CStr) -> Option<i32> {
        let mut v = 0;
        unsafe { AMediaFormat_getInt32(self.format, key.as_ptr(), &mut v) }.then_some(v)
    }

    fn i64(&self, key: &CStr) -> Option<i64> {
        let mut v = 0;
        unsafe { AMediaFormat_getInt64(self.format, key.as_ptr(), &mut v) }.then_some(v)
    }

    fn string(&self, key: &CStr) -> Option<String> {
        unsafe {
            let mut s: *const c_char = std::ptr::null();
            if AMediaFormat_getString(self.format, key.as_ptr(), &mut s) && !s.is_null() {
                return CStr::from_ptr(s).to_string_lossy().into_owned().into();
            }
        }
        None
    }

    /// A buffer's contents ("csd-0" carries a stream's parameter sets).
    fn buffer(&self, key: &CStr) -> Vec<u8> {
        unsafe {
            let mut p: *mut c_void = std::ptr::null_mut();
            let mut n: usize = 0;
            if AMediaFormat_getBuffer(self.format, key.as_ptr(), &mut p, &mut n)
                && !p.is_null()
                && n > 0
            {
                return std::slice::from_raw_parts(p as *const u8, n).to_vec();
            }
        }
        Vec::new()
    }
}

impl Drop for TrackFormat {
    fn drop(&mut self) {
        if !self.format.is_null() {
            unsafe { AMediaFormat_delete(self.format) };
        }
    }
}

/// An open file's extractor, deleted when it goes out of scope.
struct Extractor {
    extractor: *mut AMediaExtractor,
    /// The file the extractor reads, when it was opened by descriptor
    /// (the descriptor stays ours, and the extractor reads through it
    /// for as long as it lives — the field is only kept, never read).
    _file: Option<std::fs::File>,
}

// SAFETY: the handle is used from the reader's thread alone, as Media
// Foundation's readers are.
unsafe impl Send for Extractor {}

/// A copy of the file in the app's cache, for the extractor to read
/// ([`Extractor::open`]'s last way). The name comes from what the file
/// is (its path, size and date), so the same file is copied once, and
/// every later open finds its copy made; a copy still being written is
/// never taken (the bytes land in a temporary first, then are renamed).
fn copy_for_extractor(path: &str) -> std::io::Result<std::fs::File> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COPIES: AtomicU64 = AtomicU64::new(0);
    let meta = std::fs::metadata(path)?;
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    meta.len().hash(&mut h);
    if let Ok(t) = meta.modified()
        && let Ok(d) = t.duration_since(std::time::UNIX_EPOCH)
    {
        d.as_secs().hash(&mut h);
    }
    let hash = h.finish();
    let p = std::path::Path::new(path);
    let stem: String = p.file_stem().map_or("media".into(), |s| {
        s.to_string_lossy()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(40)
            .collect::<String>()
    });
    let ext = p
        .extension()
        .map_or(String::new(), |e| e.to_string_lossy().to_string());
    let name = if ext.is_empty() {
        format!("import-{hash:x}-{stem}")
    } else {
        format!("import-{hash:x}-{stem}.{ext}")
    };
    let dir = bv_platform::cache_dir()
        .ok_or_else(|| std::io::Error::other("no cache folder"))?
        .join("import");
    std::fs::create_dir_all(&dir)?;
    let to = dir.join(name);
    if !to.exists() {
        let n = COPIES.fetch_add(1, Ordering::Relaxed);
        let part = dir.join(format!(".{hash:x}-{n}.part"));
        std::fs::copy(path, &part)?;
        std::fs::rename(&part, &to)?;
    }
    std::fs::File::open(to)
}

/// The file's first bytes, as text a report may carry (anything not a
/// plain character becomes a dot): the container's own signature says
/// what the file really is, where the system's extractor only says a
/// number.
fn head_text(path: &str) -> String {
    let mut head = [0u8; 16];
    let n = std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
        .unwrap_or(0);
    head[..n]
        .iter()
        .map(|&b| {
            if (0x20..0x7f).contains(&b) {
                b as char
            } else {
                '.'
            }
        })
        .collect()
}

impl Extractor {
    fn open(path: &str) -> Result<Extractor> {
        let extractor = unsafe { AMediaExtractor_new() };
        if extractor.is_null() {
            return Err(Error::Android("the extractor could not be made".into()));
        }
        // The descriptor way first: the program opens the file itself
        // (the same access every other reader takes) and hands the
        // descriptor over — the one way every device agrees on. A
        // computer of paths can fail on shared storage (Android 10's
        // rules) or on files a maker's libraries sniff badly.
        let file = std::fs::File::open(path).ok();
        let mut descriptor = "the file could not be opened".to_string();
        if let Some(f) = &file {
            let length = f.metadata().map_or(0, |m| m.len() as i64);
            use std::os::fd::AsRawFd;
            let status =
                unsafe { AMediaExtractor_setDataSourceFd(extractor, f.as_raw_fd(), 0, length) };
            if status == 0 {
                return Ok(Extractor {
                    extractor,
                    _file: file,
                });
            }
            descriptor = format!("{status}");
        }
        // The path way, then: some containers only it sniffs (and some
        // files it alone reaches).
        let mut by_path = "the name may not hold a NUL".to_string();
        if let Ok(source) = std::ffi::CString::new(path) {
            let status = unsafe { AMediaExtractor_setDataSource(extractor, source.as_ptr()) };
            if status == 0 {
                return Ok(Extractor {
                    extractor,
                    _file: None,
                });
            }
            by_path = format!("{status}");
        }
        // The copy way, last: the shared storage's files the extractor
        // refuses by descriptor (the system's service reads the app's
        // file through its own view of the storage, and some devices'
        // views do not meet) and by path open from the app's own folder,
        // whose descriptor is a plain one — the way the system's picks
        // went until now, copied first and read after. The copy keeps
        // its name from what the file is (its path, size and date), so
        // the same file is copied once, and the next open — the
        // readers', the thumbnails' — finds it made already.
        let of_copy = match copy_for_extractor(path) {
            Ok(copy) => {
                let length = copy.metadata().map_or(0, |m| m.len() as i64);
                use std::os::fd::AsRawFd;
                let status = unsafe {
                    AMediaExtractor_setDataSourceFd(extractor, copy.as_raw_fd(), 0, length)
                };
                if status == 0 {
                    return Ok(Extractor {
                        extractor,
                        _file: Some(copy),
                    });
                }
                format!("{status}")
            }
            Err(e) => format!("none ({e})"),
        };
        unsafe { AMediaExtractor_delete(extractor) };
        // What each way said, for the report: the maker's library speaks
        // in numbers (unsupported is -10002), and the file's first bytes
        // say what the container really is.
        Err(Error::Android(format!(
            "the file's container is not understood (descriptor {descriptor}, path {by_path}, copy {of_copy}; the file's head reads \"{}\")",
            head_text(path)
        )))
    }

    fn track_count(&self) -> usize {
        unsafe { AMediaExtractor_getTrackCount(self.extractor) }
    }

    fn track_format(&self, index: usize) -> TrackFormat {
        TrackFormat {
            format: unsafe { AMediaExtractor_getTrackFormat(self.extractor, index) },
        }
    }

    fn select(&self, index: usize) -> Result<()> {
        let status = unsafe { AMediaExtractor_selectTrack(self.extractor, index) };
        if status != 0 {
            return Err(Error::Android(format!(
                "the track could not be read ({status})"
            )));
        }
        Ok(())
    }

    /// The sample at the extractor's position, into `out`: its size, its
    /// time (in µs) and its flags — `None` at the stream's end. (The
    /// decoder's input buffers arrive as uninitialized bytes and are
    /// viewed as bytes before the call; the extractor writes what it
    /// reads.)
    fn read_sample(&self, out: &mut [u8]) -> Result<Option<(usize, i64, u32)>> {
        let n =
            unsafe { AMediaExtractor_readSampleData(self.extractor, out.as_mut_ptr(), out.len()) };
        if n < 0 {
            return Ok(None);
        }
        let time = unsafe { AMediaExtractor_getSampleTime(self.extractor) };
        let flags = unsafe { AMediaExtractor_getSampleFlags(self.extractor) };
        Ok(Some((n as usize, time, flags)))
    }

    fn advance(&self) -> bool {
        unsafe { AMediaExtractor_advance(self.extractor) }
    }

    fn seek(&self, time_us: i64) -> Result<()> {
        let status = unsafe { AMediaExtractor_seekTo(self.extractor, time_us, SEEK_PREVIOUS_SYNC) };
        if status != 0 {
            return Err(Error::Android(format!("the seek failed ({status})")));
        }
        Ok(())
    }
}

impl Drop for Extractor {
    fn drop(&mut self) {
        if !self.extractor.is_null() {
            unsafe { AMediaExtractor_delete(self.extractor) };
        }
    }
}

// ---- kinds and helpers -----------------------------------------------------

fn gcd(a: u64, b: u64) -> u64 {
    let (mut a, mut b) = (a, b);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The video's frame rate, exact: `count` frames over `duration_us`
/// microseconds — the way cameras' rates land, 30000/1001 and friends. A
/// file with no length to speak of takes 30.
fn frame_rate(count: u64, duration_us: i64) -> FrameRate {
    if duration_us <= 0 || count == 0 {
        return FrameRate::FPS_30;
    }
    let num = count * (TICKS_PER_MICRO as u64);
    let den = duration_us as u64;
    let g = gcd(num, den).max(1);
    let (num, den) = (num / g, den / g);
    match (u32::try_from(num), u32::try_from(den)) {
        (Ok(n), Ok(d)) if n > 0 && d > 0 => FrameRate::new(n, d),
        _ => FrameRate::FPS_30,
    }
}

/// The kind's FourCC, as [`crate::codec`] names it.
fn codec_code(mime: &str) -> u32 {
    match mime {
        "video/avc" => crate::codec::H264,
        "video/hevc" => crate::codec::HEVC,
        "video/av01" => crate::codec::fourcc(b"av01"),
        "audio/mp4a-latm" => crate::codec::fourcc(b"mp4a"),
        _ => 0,
    }
}

/// Whether a decoder of this kind exists on the phone.
fn decodable(mime: &str) -> bool {
    MediaCodec::from_decoder_type(mime).is_some()
}

/// Walks a track's samples, counting them, for the frame rate (the file
/// itself rarely says one). The extractor is left at the track's end.
fn count_samples(ex: &Extractor, track: usize) -> u64 {
    if ex.select(track).is_err() {
        return 0;
    }
    let mut n = 0;
    while n < SAMPLE_WALK_CAP && ex.advance() {
        n += 1;
    }
    n
}

/// The decoder's output shape, as its format tells it: how far apart the
/// rows are, how tall the picture's buffer is, and whether the chroma
/// rows are side by side (semi-planar) or in planes of their own.
#[derive(Clone, Copy)]
struct Layout {
    stride: usize,
    slice_height: usize,
    planar: bool,
}

impl Layout {
    /// Reads the decoder's output format. A tiled or unknown color is an
    /// error the user is told about, not a broken picture.
    fn of(format: &MediaFormat, width: usize, height: usize) -> Result<Layout> {
        let stride = format.i32("stride").map_or(width as i32, |s| s.max(1));
        let slice_height = format
            .i32("slice-height")
            .map_or(height as i32, |s| s.max(1));
        let color = format.i32("color-format").unwrap_or(COLOR_SEMI_PLANAR);
        let planar = match color {
            COLOR_PLANAR => true,
            COLOR_SEMI_PLANAR | COLOR_FLEXIBLE => false,
            COLOR_YUV_P010 => {
                return Err(Error::Android(
                    "ten-bit phone footage is not read yet".into(),
                ));
            }
            other => {
                return Err(Error::Android(format!(
                    "the decoder's color layout ({other:#x}) is one this build does not read"
                )));
            }
        };
        Ok(Layout {
            stride: stride as usize,
            slice_height: slice_height as usize,
            planar,
        })
    }
}

/// Builds a `VideoFrame` from the decoder's 4:2:0 buffer, taking the
/// rows apart by the buffer's stride (the chip decides it, not the
/// picture's width). `pts_us` is the picture's time, `duration` its
/// length (the track's frame rate, in ticks).
fn frame_of(
    data: &[u8],
    layout: &Layout,
    width: usize,
    height: usize,
    pts_us: i64,
    duration: Tick,
) -> VideoFrame {
    let (w, h) = (width, height);
    let (cw, ch) = (w / 2, h / 2);
    let stride = layout.stride;
    let slice = layout.slice_height;
    let uv_stride = if layout.planar { stride / 2 } else { stride };
    let chroma_at = stride * slice;

    let mut y = Plane::new_u8(w, h, 0);
    let mut u = Plane::new_u8(cw, ch, 0);
    let mut v = Plane::new_u8(cw, ch, 0);
    if let (PlaneData::U8(yd), PlaneData::U8(ud), PlaneData::U8(vd)) =
        (&mut y.data, &mut u.data, &mut v.data)
    {
        for r in 0..h {
            let at = (r * stride).min(data.len());
            let take = w.min(data.len().saturating_sub(at));
            let to = r * w;
            yd[to..to + take].copy_from_slice(&data[at..at + take]);
        }
        if layout.planar {
            let v_at = chroma_at + uv_stride * uv_rows(ch);
            for r in 0..ch {
                let at = (chroma_at + r * uv_stride).min(data.len());
                let take = cw.min(data.len().saturating_sub(at));
                let to = r * cw;
                ud[to..to + take].copy_from_slice(&data[at..at + take]);
                let at = (v_at + r * uv_stride).min(data.len());
                let take = cw.min(data.len().saturating_sub(at));
                vd[to..to + take].copy_from_slice(&data[at..at + take]);
            }
        } else {
            // Cb and Cr side by side, one row of pairs per chroma row.
            for r in 0..ch {
                let at = chroma_at + r * uv_stride;
                for p in 0..cw {
                    let i = at + p * 2;
                    if i + 1 < data.len() {
                        let to = r * cw + p;
                        ud[to] = data[i];
                        vd[to] = data[i + 1];
                    }
                }
            }
        }
    }
    VideoFrame {
        width: w as u32,
        height: h as u32,
        format: PixelFormat::Yuv420P8,
        color: ColorInfo::guess_for(w as u32, h as u32),
        planes: vec![y, u, v],
        pts: Tick::from_timescale(pts_us.max(0), 1_000_000),
        duration,
    }
}

/// How many chroma rows the buffer keeps (its own slice height, half).
fn uv_rows(slice_height: usize) -> usize {
    (slice_height / 2).max(1)
}

// ---- probe ------------------------------------------------------------------

pub fn probe(path: &str) -> Result<Probe> {
    let ex = Extractor::open(path)?;
    let mut video: Option<VideoInfo> = None;
    let mut audio_streams: Vec<AudioInfo> = Vec::new();
    let mut duration_us: i64 = 0;
    for i in 0..ex.track_count() {
        let f = ex.track_format(i);
        let Some(mime) = f.string(c"mime") else {
            continue;
        };
        duration_us = duration_us.max(f.i64(c"duration").unwrap_or(0));
        if mime.starts_with("video/") && video.is_none() {
            let width = f.i32(c"width").unwrap_or(0).max(0) as u32;
            let height = f.i32(c"height").unwrap_or(0).max(0) as u32;
            let count = count_samples(&ex, i);
            video = Some(VideoInfo {
                width,
                height,
                frame_rate: frame_rate(count, duration_us),
                codec: codec_code(&mime),
                decodable: decodable(&mime),
                pixel_aspect: (1, 1),
                field_order: FieldOrder::Progressive,
            });
        } else if mime.starts_with("audio/") {
            audio_streams.push(AudioInfo {
                sample_rate: SampleRate(f.i32(c"sample-rate").unwrap_or(48_000).max(1) as u32),
                channels: f.i32(c"channel-count").unwrap_or(2).max(1) as u16,
                codec: codec_code(&mime),
                decodable: mime == "audio/mp4a-latm" && decodable(&mime),
            });
        }
    }
    if video.is_none() && audio_streams.is_empty() {
        return Err(Error::NoStream);
    }
    let audio = audio_streams.first().copied();
    Ok(Probe {
        duration: Tick::from_timescale(duration_us.max(0), 1_000_000),
        video,
        audio,
        audio_streams,
    })
}

// ---- the decoder's pieces ---------------------------------------------------

/// The shape a track gave: its index in the file, its mime, its size and
/// its rate (counted against the duration when the file says nothing).
struct Track {
    index: usize,
    mime: String,
    width: u32,
    height: u32,
    rate: FrameRate,
}

/// The `nth` track of a kind (`skip` streams of the kind gone before).
fn find_track(ex: &Extractor, kind: &str, skip: usize) -> Result<(Track, TrackFormat)> {
    let mut seen = 0usize;
    let mut duration_us = 0i64;
    for i in 0..ex.track_count() {
        let f = ex.track_format(i);
        duration_us = duration_us.max(f.i64(c"duration").unwrap_or(0));
        let Some(mime) = f.string(c"mime") else {
            continue;
        };
        if !mime.starts_with(kind) {
            continue;
        }
        if seen < skip {
            seen += 1;
            continue;
        }
        let width = f.i32(c"width").unwrap_or(0).max(0) as u32;
        let height = f.i32(c"height").unwrap_or(0).max(0) as u32;
        let count = count_samples(ex, i);
        return Ok((
            Track {
                index: i,
                mime: mime.clone(),
                width,
                height,
                rate: frame_rate(count, duration_us),
            },
            f,
        ));
    }
    Err(Error::NoStream)
}

/// What the track's format tells the decoder to start with: the mime,
/// the size, and the stream's parameter sets ("csd-0"), which the file's
/// headers carried.
fn decoder_config(f: &TrackFormat, mime: &str, width: u32, height: u32) -> MediaFormat {
    let mut cfg = MediaFormat::new();
    cfg.set_str("mime", mime);
    cfg.set_i32("width", width as i32);
    cfg.set_i32("height", height as i32);
    let csd = f.buffer(c"csd-0");
    if !csd.is_empty() {
        cfg.set_buffer("csd-0", &csd);
    }
    cfg
}

/// One round of feeding: the next sample of the file into a free input
/// buffer, the stream's end flagged when it has run out. `true` when a
/// sample went in.
fn feed(ex: &Extractor, codec: &MediaCodec, fed_all: &mut bool) -> Result<bool> {
    if *fed_all {
        return Ok(false);
    }
    match codec.dequeue_input_buffer(Duration::from_millis(5)) {
        Ok(DequeuedInputBufferResult::Buffer(mut b)) => {
            // The decoder's input buffers are uninitialized bytes; the
            // extractor writes what it reads, so the view is bytes.
            // SAFETY: the two types share a layout, and the length is
            // the buffer's own.
            let bytes = unsafe {
                let buf = b.buffer_mut();
                std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast(), buf.len())
            };
            match ex.read_sample(bytes) {
                Ok(Some((n, time_us, _flags))) => {
                    codec
                        .queue_input_buffer(b, 0, n, time_us.max(0) as u64, 0)
                        .map_err(|e| Error::Android(format!("a sample was refused: {e:?}")))?;
                    Ok(true)
                }
                Ok(None) => {
                    codec
                        .queue_input_buffer(b, 0, 0, 0, FLAG_END_OF_STREAM)
                        .map_err(|e| Error::Android(format!("the end was refused: {e:?}")))?;
                    *fed_all = true;
                    Ok(false)
                }
                Err(e) => Err(e),
            }
        }
        Ok(DequeuedInputBufferResult::TryAgainLater) => Ok(false),
        Err(e) => Err(Error::Android(format!(
            "the decoder stopped answering: {e:?}"
        ))),
    }
}

// ---- video ------------------------------------------------------------------

pub struct VideoDecoder {
    ex: Extractor,
    codec: MediaCodec,
    info: VideoInfo,
    /// The output's shape, once the decoder told it.
    layout: Option<Layout>,
    /// The newest picture that starts at or before the time asked (the
    /// one the time falls inside) — handed over when a later picture
    /// proves it was the one wanted.
    covering: Option<Arc<VideoFrame>>,
    /// The extractor has run out of samples.
    fed_all: bool,
    /// The decoder has said the stream's end.
    eos: bool,
}

// SAFETY: the handles are used from the reader's thread alone, as Media
// Foundation's are.
unsafe impl Send for VideoDecoder {}

impl std::fmt::Debug for VideoDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoDecoder")
            .field("info", &self.info)
            .finish()
    }
}

impl VideoDecoder {
    pub fn open(path: &str) -> Result<VideoDecoder> {
        let ex = Extractor::open(path)?;
        let (track, f) = find_track(&ex, "video/", 0)?;
        if !decodable(&track.mime) {
            return Err(Error::Android(format!(
                "this phone has no {} decoder",
                track.mime
            )));
        }
        let info = VideoInfo {
            width: track.width,
            height: track.height,
            frame_rate: track.rate,
            codec: codec_code(&track.mime),
            decodable: true,
            pixel_aspect: (1, 1),
            field_order: FieldOrder::Progressive,
        };
        ex.select(track.index)?;
        let cfg = decoder_config(&f, &track.mime, track.width, track.height);
        let codec = MediaCodec::from_decoder_type(&track.mime)
            .ok_or_else(|| Error::Android(format!("this phone has no {} decoder", track.mime)))?;
        codec
            .configure(&cfg, None, MediaCodecDirection::Decoder)
            .map_err(|e| Error::Android(format!("the decoder would not start: {e:?}")))?;
        codec
            .start()
            .map_err(|e| Error::Android(format!("the decoder would not start: {e:?}")))?;
        Ok(VideoDecoder {
            ex,
            codec,
            info,
            layout: None,
            covering: None,
            fed_all: false,
            eos: false,
        })
    }

    pub fn on_graphics_card(&self) -> bool {
        false
    }

    pub fn info(&self) -> VideoInfo {
        self.info
    }

    pub fn frame_at(&mut self, t: Tick) -> Result<Arc<VideoFrame>> {
        self.frame_at_with(t, &mut crate::Straight)
    }

    pub fn frame_at_with(&mut self, t: Tick, way: &mut dyn Way) -> Result<Arc<VideoFrame>> {
        if self.eos {
            return self.covering.take().ok_or(Error::Interrupted);
        }
        let t_us = t.0 / TICKS_PER_MICRO;
        self.ex.seek(t_us)?;
        self.codec
            .flush()
            .map_err(|e| Error::Android(format!("the decoder would not seek: {e:?}")))?;
        self.fed_all = false;
        for _ in 0..TRIES * 2 {
            feed(&self.ex, &self.codec, &mut self.fed_all)?;
            match self.codec.dequeue_output_buffer(Duration::from_millis(5)) {
                Ok(DequeuedOutputBufferInfoResult::Buffer(b)) => {
                    let pts_us = b.info().presentation_time_us();
                    let end = b.info().flags() & FLAG_END_OF_STREAM != 0;
                    if end {
                        // The decoder said the stream is over: what was
                        // decoded before is the answer, if anything.
                        self.codec
                            .release_output_buffer(b, false)
                            .map_err(|e| Error::Android(format!("a picture was lost: {e:?}")))?;
                        self.eos = true;
                        return self.covering.take().ok_or(Error::Interrupted);
                    }
                    if self.layout.is_none() {
                        self.layout = Some(Layout::of(
                            &self.codec.output_format(),
                            self.info.width as usize,
                            self.info.height as usize,
                        )?);
                    }
                    let layout = self.layout.ok_or_else(|| {
                        Error::Android("the decoder's picture shape is not known".into())
                    })?;
                    let duration = Tick(
                        TICKS * self.info.frame_rate.den as i64
                            / self.info.frame_rate.num.max(1) as i64,
                    );
                    let frame = Arc::new(frame_of(
                        b.buffer(),
                        &layout,
                        self.info.width as usize,
                        self.info.height as usize,
                        pts_us,
                        duration,
                    ));
                    self.codec
                        .release_output_buffer(b, false)
                        .map_err(|e| Error::Android(format!("a picture was lost: {e:?}")))?;
                    let pts = frame.pts;
                    if pts.0 <= t.0 {
                        // Still before the time asked: the way may want
                        // it, and it stays as the picture the time falls
                        // inside.
                        if !way.go_on() {
                            self.covering = Some(frame);
                            return Err(Error::Interrupted);
                        }
                        if way.want() {
                            way.show(&frame);
                        }
                        self.covering = Some(frame);
                    } else {
                        // A picture that starts after the time: the one
                        // before it is the answer, if there was one.
                        return Ok(self.covering.take().unwrap_or(frame));
                    }
                }
                Ok(DequeuedOutputBufferInfoResult::TryAgainLater) => {}
                Ok(_) => {}
                Err(e) => {
                    return Err(Error::Android(format!(
                        "the decoder stopped answering: {e:?}"
                    )));
                }
            }
            if self.fed_all && self.eos {
                return self.covering.take().ok_or(Error::Interrupted);
            }
        }
        Err(Error::Android("the decoder stopped answering".into()))
    }
}

// ---- the packets of a video -------------------------------------------------

/// The compressed packets of a video track, read one at a time, for
/// BananaV's own decoders (ProRes and friends re-muxed as they lie).
pub struct PacketReader {
    ex: Extractor,
    info: VideoInfo,
    scratch: Vec<u8>,
    eos: bool,
}

// SAFETY: as for `VideoDecoder`.
unsafe impl Send for PacketReader {}

impl std::fmt::Debug for PacketReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PacketReader")
            .field("info", &self.info)
            .finish()
    }
}

impl PacketReader {
    pub fn video(path: &str) -> Result<PacketReader> {
        let ex = Extractor::open(path)?;
        let (track, _f) = find_track(&ex, "video/", 0)?;
        let info = VideoInfo {
            width: track.width,
            height: track.height,
            frame_rate: track.rate,
            codec: codec_code(&track.mime),
            decodable: decodable(&track.mime),
            pixel_aspect: (1, 1),
            field_order: FieldOrder::Progressive,
        };
        ex.select(track.index)?;
        Ok(PacketReader {
            ex,
            info,
            scratch: Vec::new(),
            eos: false,
        })
    }

    pub fn info(&self) -> VideoInfo {
        self.info
    }

    pub fn seek(&mut self, t: Tick) -> Result<()> {
        self.ex.seek(t.0 / TICKS_PER_MICRO)?;
        self.eos = false;
        Ok(())
    }

    /// The next packet of the track, or `None` at the stream's end.
    pub fn next_packet(&mut self) -> Result<Option<Packet>> {
        if self.eos {
            return Ok(None);
        }
        let mut scratch = std::mem::take(&mut self.scratch);
        if scratch.capacity() < 1 << 20 {
            scratch.reserve(1 << 20);
        }
        let got = self.ex.read_sample(&mut scratch)?;
        match got {
            Some((n, time_us, flags)) => {
                scratch.truncate(n);
                let packet = Packet {
                    data: scratch,
                    time: time_us.max(0) * 10,
                    duration: 0,
                    decode_time: None,
                    keyframe: flags & EXTRACTOR_SYNC != 0,
                };
                self.scratch = Vec::with_capacity((1 << 20).max(packet.data.len()));
                let more = self.ex.advance();
                if flags & EXTRACTOR_EOS != 0 || !more {
                    self.eos = true;
                }
                Ok(Some(packet))
            }
            None => {
                self.scratch = scratch;
                self.eos = true;
                Ok(None)
            }
        }
    }
}

// ---- sound ------------------------------------------------------------------

pub struct AudioDecoder {
    ex: Extractor,
    codec: MediaCodec,
    rate: u32,
    channels: usize,
    /// Decoded frames held ready, one plane per channel.
    buf: Vec<Vec<f32>>,
    /// The sample index the buffered sound starts at.
    buf_start: i64,
    fed_all: bool,
    eos: bool,
}

// SAFETY: as for `VideoDecoder`.
unsafe impl Send for AudioDecoder {}

impl std::fmt::Debug for AudioDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioDecoder")
            .field("rate", &self.rate)
            .field("channels", &self.channels)
            .finish()
    }
}

impl AudioDecoder {
    pub fn open(path: &str) -> Result<AudioDecoder> {
        Self::open_stream(path, 0)
    }

    pub fn open_stream(path: &str, index: usize) -> Result<AudioDecoder> {
        Self::open_track(path, index)
    }

    /// Opens the stream with the given packet decoder (the desktop's
    /// answer for AC-3). On the phone the stream opens with MediaCodec
    /// when it has a decoder for it; the packet decoder is a desktop's
    /// and is left unused.
    pub fn open_with(
        path: &str,
        index: usize,
        _decoder: Box<dyn crate::PacketDecoder>,
    ) -> Result<AudioDecoder> {
        Self::open_track(path, index)
    }

    fn open_track(path: &str, index: usize) -> Result<AudioDecoder> {
        let ex = Extractor::open(path)?;
        let (track, f) = find_track(&ex, "audio/", index)?;
        if track.mime != "audio/mp4a-latm" {
            return Err(Error::Android(format!(
                "this phone has no {} decoder",
                track.mime
            )));
        }
        if !decodable(&track.mime) {
            return Err(Error::Android("this phone has no AAC decoder".into()));
        }
        let rate = f.i32(c"sample-rate").unwrap_or(48_000).max(1) as u32;
        let channels = f.i32(c"channel-count").unwrap_or(2).max(1) as usize;
        ex.select(track.index)?;
        let cfg = decoder_config(&f, &track.mime, 0, 0);
        let codec = MediaCodec::from_decoder_type(&track.mime)
            .ok_or_else(|| Error::Android("this phone has no AAC decoder".into()))?;
        codec
            .configure(&cfg, None, MediaCodecDirection::Decoder)
            .map_err(|e| Error::Android(format!("the decoder would not start: {e:?}")))?;
        codec
            .start()
            .map_err(|e| Error::Android(format!("the decoder would not start: {e:?}")))?;
        Ok(AudioDecoder {
            ex,
            codec,
            rate,
            channels,
            buf: Vec::new(),
            buf_start: 0,
            fed_all: false,
            eos: false,
        })
    }

    pub fn info(&self) -> AudioInfo {
        crate::AudioInfo {
            sample_rate: SampleRate(self.rate),
            channels: self.channels as u16,
            codec: crate::codec::fourcc(b"mp4a"),
            decodable: true,
        }
    }

    /// The frames from `start` (a sample index) on: seeked to, decoded,
    /// and handed over planar.
    pub fn read(&mut self, start: i64, frames: usize) -> Result<AudioBuffer> {
        let wanted = start.saturating_add(frames as i64);
        let holds = !self.buf.is_empty()
            && start >= self.buf_start
            && start + frames as i64
                <= self.buf_start + self.buf.first().map_or(0, |c| c.len() as i64);
        if !holds {
            // From a little earlier, for the compressed frames to be
            // whole (a frame of AAC carries a thousand samples).
            let from = (start - 1024).max(0);
            let from_us = SampleRate(self.rate).sample_start(from).0 / TICKS_PER_MICRO;
            self.ex.seek(from_us)?;
            self.codec
                .flush()
                .map_err(|e| Error::Android(format!("the decoder would not seek: {e:?}")))?;
            self.buf = vec![Vec::new(); self.channels];
            self.buf_start = from;
            self.fed_all = false;
            self.eos = false;
        }
        for _ in 0..TRIES * 2 {
            let have = self.buf.first().map_or(0, |c| c.len() as i64);
            if self.buf_start + have >= wanted || self.eos {
                break;
            }
            feed(&self.ex, &self.codec, &mut self.fed_all)?;
            match self.codec.dequeue_output_buffer(Duration::from_millis(5)) {
                Ok(DequeuedOutputBufferInfoResult::Buffer(b)) => {
                    let end = b.info().flags() & FLAG_END_OF_STREAM != 0;
                    let (off, size) = (
                        b.info().offset().max(0) as usize,
                        b.info().size().max(0) as usize,
                    );
                    // The PCM is copied out before the buffer goes back.
                    let pcm = if size > 0 {
                        Some(b.buffer()[off..off + size].to_vec())
                    } else {
                        None
                    };
                    self.codec
                        .release_output_buffer(b, false)
                        .map_err(|e| Error::Android(format!("sound was lost: {e:?}")))?;
                    if let Some(pcm) = pcm {
                        self.take_pcm(&pcm);
                    }
                    if end {
                        self.eos = true;
                    }
                }
                Ok(DequeuedOutputBufferInfoResult::TryAgainLater) => {}
                Ok(_) => {}
                Err(e) => {
                    return Err(Error::Android(format!(
                        "the decoder stopped answering: {e:?}"
                    )));
                }
            }
        }
        // Cut what comes before `start`, and pad what runs short at the
        // end (the file's own end reads as silence, as everywhere).
        let mut out: Vec<Vec<f32>> = self
            .buf
            .iter()
            .map(|c| c[(start - self.buf_start).max(0) as usize..].to_vec())
            .collect();
        let have = out.first().map_or(0, |c| c.len());
        if have < frames && self.eos {
            for c in &mut out {
                c.resize(frames, 0.0);
            }
        }
        Ok(AudioBuffer {
            sample_rate: SampleRate(self.rate),
            layout: ChannelLayout::from_count(self.channels),
            channels: out,
        })
    }

    /// The decoder's PCM16 output, split into the planes and scaled to
    /// the floats the mixer reads.
    fn take_pcm(&mut self, data: &[u8]) {
        let samples = data.len() / 2 / self.channels.max(1);
        let mut at = 0;
        for _ in 0..samples {
            for c in &mut self.buf {
                if at + 1 < data.len() {
                    let v = i16::from_le_bytes([data[at], data[at + 1]]);
                    c.push(v as f32 / 32_768.0);
                }
                at += 2;
            }
        }
    }
}
