//! The phone's encoders: Android's MediaCodec through the NDK
//! (libmediandk) — H.264, HEVC and sometimes AV1 in hardware, the ones
//! the chip's maker ships, and AAC in software. They are fed like Media
//! Foundation's (`encode.rs`): video as [`VideoFrame::packed_420`] lays
//! it out (NV12, or P010 for ten bits), sound as interleaved floats;
//! the compressed packets go into BananaV's own MP4 writer, as on every
//! other system. The render dialog's lists read the vendor Software, the
//! one bucket a MediaCodec encoder maps to; the render's progress shows
//! the encoder's own name (`c2.mtk.avc.encoder` and friends), which
//! tells the chip.

use std::time::Duration;

use ndk::media::media_codec::{
    DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection,
};
use ndk::media::media_format::MediaFormat;

use bv_core::VideoFrame;

use crate::{
    AudioEncoderSettings, Codec, EncoderInfo, Error, Packet, RateControl, Result, Vendor,
    VideoEncoderSettings,
};

/// 100 ns units, as every time in this crate keeps.
const HNS: i64 = 10_000_000;

/// MediaCodec's buffer flags (NdkMediaCodec.h).
const FLAG_KEY_FRAME: u32 = 1;
const FLAG_CODEC_CONFIG: u32 = 2;
const FLAG_END_OF_STREAM: u32 = 4;

/// The colors the phone's encoders take, as Java's MediaCodecInfo numbers
/// them: flexible 4:2:0 (NV12's layout, with the encoder's own stride),
/// 8 bits; its ten-bit shape, P010, the same planes in the high bits of
/// little-endian 16-bit words; and the plain semi-planar NV12, the
/// fallback of the encoders that refuse the flexible one.
const COLOR_420_FLEXIBLE: i32 = 2_135_033_992;
const COLOR_YUV_P010: i32 = 54;
const COLOR_420_SEMI_PLANAR: i32 = 21;

/// How an encoder spends its bits, as Java numbers the modes: variable
/// around the average, constant.
const BITRATE_MODE_VBR: i32 = 1;
const BITRATE_MODE_CBR: i32 = 2;

/// The profiles, as Java numbers them: H.264 High; HEVC Main and Main 10.
const PROFILE_AVC_HIGH: i32 = 8;
const PROFILE_HEVC_MAIN: i32 = 1;
const PROFILE_HEVC_MAIN10: i32 = 2;

/// How long a full input buffer or a quiet output may take before the
/// encoder is taken for gone: far more than a frame of 8K needs.
const TRIES: usize = 1_000;

/// The MediaCodec kind a codec of BananaV's maps to (only the ones a
/// phone has something to encode with).
fn mime(codec: Codec) -> Option<&'static str> {
    match codec {
        Codec::H264 => Some("video/avc"),
        Codec::Hevc => Some("video/hevc"),
        Codec::Av1 => Some("video/av01"),
        Codec::Aac => Some("audio/mp4a-latm"),
        _ => None,
    }
}

/// Whether the phone has an encoder of this kind: made and released at
/// once (`encoders` runs once per process).
fn has_encoder(kind: &str) -> bool {
    MediaCodec::from_encoder_type(kind).is_some()
}

/// The kind's name for the lists and the render's progress. (The
/// encoder's own name, `AMediaCodec_getName`, exists from Android 9 only,
/// and a symbol the system's library lacks would keep the program from
/// loading on the 8s: the static name stands in.)
fn encoder_name(kind: &str) -> &'static str {
    match kind {
        "video/avc" => "MediaCodec H.264",
        "video/hevc" => "MediaCodec HEVC",
        "video/av01" => "MediaCodec AV1",
        _ => "MediaCodec AAC",
    }
}

/// How many kinds of codec the phone's media services list: the regular
/// ones (the encoder and decoder kinds the system keeps), as Java's
/// MediaCodecList counts them.
const REGULAR_CODECS: i32 = 0;

/// The phone's media services' answer, through the JVM: every encoder
/// of `kind` it lists as (name, hardware), the chip's own first. No JVM
/// to ask (a test, a plain process) or a phone that will not say: an
/// empty list.
///
/// The framework's own pick (`from_encoder_type`) takes the first
/// encoder of the list it keeps, which on some phones is the software
/// one — this is how the chip's own is found and made by its name
/// instead.
fn java_encoders(kind: &str) -> Vec<(String, bool)> {
    use jni::{JavaVM, jni_sig, jni_str};

    // A call that fails leaves the system's exception behind, and one
    // left pending refuses every later call on this thread: cleared
    // each time.
    fn clean<T>(env: &mut jni::Env<'_>, tried: jni::errors::Result<T>) -> Option<T> {
        tried
            .map_err(|_| {
                env.exception_clear();
            })
            .ok()
    }

    let vm = unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) };
    vm.attach_current_thread(
        |env| -> std::result::Result<Vec<(String, bool)>, jni::errors::Error> {
            let tried = env.new_object(
                jni_str!("java/media/MediaCodecList"),
                jni_sig!("(I)V"),
                &[jni::objects::JValue::Int(REGULAR_CODECS)],
            );
            let Some(list) = clean(env, tried) else {
                return Ok(Vec::new());
            };
            let tried = env
                .call_method(
                    &list,
                    jni_str!("getCodecInfos"),
                    jni_sig!("()[Ljava/media/MediaCodecInfo;"),
                    &[],
                )
                .and_then(|v| v.l());
            let Some(infos_j) = clean(env, tried) else {
                return Ok(Vec::new());
            };
            let tried = env.cast_local::<jni::objects::JObjectArray<'_>>(infos_j);
            let Some(infos) = clean(env, tried) else {
                return Ok(Vec::new());
            };
            let tried = infos.len(env);
            let Some(count) = clean(env, tried) else {
                return Ok(Vec::new());
            };
            let mut out = Vec::new();
            for i in 0..count {
                let tried = infos.get_element(env, i);
                let Some(info) = clean(env, tried) else {
                    continue;
                };
                // Android 10 names the chip's own; the 8s and 9s say which
                // are software only.
                let tried = env.call_method(
                    &info,
                    jni_str!("isHardwareAccelerated"),
                    jni_sig!("()Z"),
                    &[],
                );
                let hardware = match clean(env, tried).and_then(|v| v.z().ok()) {
                    Some(hw) => hw,
                    None => {
                        let tried = env.call_method(
                            &info,
                            jni_str!("isSoftwareOnly"),
                            jni_sig!("()Z"),
                            &[],
                        );
                        clean(env, tried)
                            .and_then(|v| v.z().ok())
                            .map(|s| !s)
                            .unwrap_or(false)
                    }
                };
                let tried = env
                    .call_method(
                        &info,
                        jni_str!("getSupportedTypes"),
                        jni_sig!("()[Ljava/lang/String;"),
                        &[],
                    )
                    .and_then(|v| v.l());
                let Some(types_j) = clean(env, tried) else {
                    continue;
                };
                let tried = env.cast_local::<jni::objects::JObjectArray<'_>>(types_j);
                let Some(types) = clean(env, tried) else {
                    continue;
                };
                let tried = types.len(env);
                let Some(types_n) = clean(env, tried) else {
                    continue;
                };
                let mut supports = false;
                for t in 0..types_n {
                    let tried = types.get_element(env, t);
                    let Some(type_j) = clean(env, tried) else {
                        continue;
                    };
                    let tried = env.cast_local::<jni::objects::JString<'_>>(type_j);
                    let Some(type_s) = clean(env, tried) else {
                        continue;
                    };
                    if type_s.to_string() == kind {
                        supports = true;
                        break;
                    }
                }
                if !supports {
                    continue;
                }
                let tried = env.call_method(
                    &info,
                    jni_str!("getName"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                );
                let name = clean(env, tried)
                    .and_then(|v| v.l().ok())
                    .and_then(|n| clean(env, env.cast_local::<jni::objects::JString<'_>>(n)))
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                if !name.is_empty() {
                    out.push((name, hardware));
                }
            }
            // The chip's own first.
            out.sort_by_key(|(_, hw)| !*hw);
            Ok(out)
        },
    )
    .unwrap_or_default()
}

/// Every encoder of the phone, listed on the first call.
pub fn encoders() -> &'static [EncoderInfo] {
    static LIST: std::sync::OnceLock<Vec<EncoderInfo>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let mut out = Vec::new();
        for kind in ["video/avc", "video/hevc", "video/av01"] {
            if has_encoder(kind) {
                // The chip's own one, asked of the phone's media
                // services (no JVM to ask: the framework's pick stands,
                // and software it is to the list).
                let hardware = java_encoders(kind).iter().any(|(_, hw)| *hw);
                out.push(EncoderInfo {
                    codec: match kind {
                        "video/avc" => Codec::H264,
                        "video/hevc" => Codec::Hevc,
                        _ => Codec::Av1,
                    },
                    vendor: if hardware {
                        Vendor::Phone
                    } else {
                        Vendor::Software
                    },
                    name: encoder_name(kind).to_owned(),
                    hardware,
                    index: 0,
                });
            }
        }
        if has_encoder("audio/mp4a-latm") {
            out.push(EncoderInfo {
                codec: Codec::Aac,
                vendor: Vendor::Software,
                name: encoder_name("audio/mp4a-latm").to_owned(),
                hardware: false,
                index: 0,
            });
        }
        out
    })
}

/// A video encoder of the phone, fed 4:2:0 frames (8 bits as NV12, 10
/// bits as P010), as Media Foundation's is.
pub struct VideoEncoder {
    codec: MediaCodec,
    settings: VideoEncoderSettings,
    name: String,
    /// The bytes of a frame, [`VideoFrame::packed_420`]'s size at the
    /// encoder's size.
    frame_bytes: usize,
    /// The parameter sets the encoder gave at its start (H.264's SPS and
    /// PPS, Annex B): `sequence_header` hands them to the MP4 writer.
    csd: Option<Vec<u8>>,
}

// SAFETY: the handle is a plain pointer, used from the render's thread
// alone, as Media Foundation's encoders are.
unsafe impl Send for VideoEncoder {}

impl std::fmt::Debug for VideoEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoEncoder")
            .field("name", &self.name)
            .field("settings", &self.settings)
            .finish()
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        // The codec is let go of stopped: deleted still running, the
        // chip's session lingers (the encoder answers nothing the next
        // render asks, the phone having no encoder left to give), and
        // its own delete of a running one can error besides.
        let _ = self.codec.stop();
    }
}

impl VideoEncoder {
    pub fn new(s: VideoEncoderSettings) -> Result<VideoEncoder> {
        let Some(kind) = mime(s.codec).filter(|m| m.starts_with("video/")) else {
            return Err(Error::Android(format!(
                "MediaCodec has no {s:?} video encoder"
            )));
        };
        // The chip's own encoder, made by its name: the phone's media
        // services say which of the encoders of `kind` are hardware,
        // and the framework's own pick (the first of its list) is the
        // software one on some phones. None to make by name: the
        // framework's pick stands.
        let mut made = None;
        for (name, hardware) in java_encoders(kind) {
            if !hardware {
                break;
            }
            if let Some(codec) = MediaCodec::from_codec_name(&name) {
                made = Some((codec, name));
                break;
            }
        }
        let (codec, name) = match made {
            Some(made) => made,
            None => {
                let codec = MediaCodec::from_encoder_type(kind)
                    .ok_or_else(|| Error::Android(format!("this phone has no {kind} encoder")))?;
                (codec, encoder_name(kind).to_owned())
            }
        };
        let mut f = MediaFormat::new();
        f.set_str("mime", kind);
        f.set_i32("width", s.width as i32);
        f.set_i32("height", s.height as i32);
        f.set_i64("bitrate", s.bitrate as i64);
        // An input buffer holds one frame.
        f.set_i32(
            "max-input-size",
            (s.width as usize * s.height as usize * 3 / 2
                + if s.ten_bit {
                    s.width as usize * s.height as usize
                } else {
                    0
                }) as i32,
        );
        f.set_i32("frame-rate", (s.frame_rate.as_f64().round() as i32).max(1));
        let fps = s.frame_rate.as_f64().max(1.0);
        // One keyframe every `gop` frames, in whole seconds, as the key
        // asks.
        f.set_i32(
            "i-frame-interval",
            (((s.gop.max(1) as f64) / fps) + 0.5) as i32,
        );
        f.set_i32(
            "bitrate-mode",
            match s.rate_control {
                RateControl::Cbr => BITRATE_MODE_CBR,
                _ => BITRATE_MODE_VBR,
            },
        );
        let flexible = if s.ten_bit {
            f.set_i32("color-format", COLOR_YUV_P010);
            if s.codec == Codec::Hevc {
                f.set_i32("profile", PROFILE_HEVC_MAIN10);
            }
            false
        } else {
            f.set_i32("color-format", COLOR_420_FLEXIBLE);
            match s.codec {
                Codec::H264 => f.set_i32("profile", PROFILE_AVC_HIGH),
                Codec::Hevc => f.set_i32("profile", PROFILE_HEVC_MAIN),
                _ => {}
            }
            true
        };
        codec
            .configure(&f, None, MediaCodecDirection::Encoder)
            // A few encoders refuse the flexible color: the plain
            // semi-planar one is the same layout without the negotiation.
            .or_else(|e| {
                if flexible {
                    f.set_i32("color-format", COLOR_420_SEMI_PLANAR);
                    codec.configure(&f, None, MediaCodecDirection::Encoder)
                } else {
                    Err(e)
                }
            })
            .map_err(|e| {
                Error::Android(format!(
                    "the {name} encoder would not take {}×{} ({kind}): {e:?}",
                    s.width, s.height
                ))
            })?;
        codec
            .start()
            .map_err(|e| Error::Android(format!("the {name} encoder would not start: {e:?}")))?;
        let (w, h) = (s.width as usize, s.height as usize);
        let frame_bytes = (w * h + 2 * (w / 2) * (h / 2)) * if s.ten_bit { 2 } else { 1 };
        Ok(VideoEncoder {
            codec,
            settings: s,
            name,
            frame_bytes,
            csd: None,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The parameter sets the encoder gave (H.264's SPS and PPS, Annex B).
    pub fn sequence_header(&self) -> Option<Vec<u8>> {
        self.csd.clone().filter(|b| !b.is_empty())
    }

    /// The stream's parameter sets out of the encoder's output format
    /// ("csd-0", and "csd-1" where an encoder splits them). Some never
    /// send them as a codec-config buffer — the phone's own among them —
    /// and some repeat them in the format alone, so this is asked again
    /// after every pull until they are in.
    fn take_csd(&mut self) {
        if self.csd.is_some() {
            return;
        }
        let f = self.codec.output_format();
        let mut csd = f.buffer("csd-0").unwrap_or_default().to_vec();
        if let Some(more) = f.buffer("csd-1") {
            csd.extend_from_slice(more);
        }
        if !csd.is_empty() {
            self.csd = Some(csd);
        }
    }

    /// Encodes a 4:2:0 frame shown at `time` for `duration` (100 ns units);
    /// returns the packets that are ready.
    pub fn encode(&mut self, f: &VideoFrame, time: i64, duration: i64) -> Result<Vec<Packet>> {
        let packed = f.packed_420(self.settings.ten_bit);
        self.encode_packed(&packed, time, duration)
    }

    /// Encodes a frame packed already as [`VideoFrame::packed_420`] lays
    /// it out (NV12, or P010 for a 10-bit encoder) at the encoder's size.
    pub fn encode_packed(&mut self, data: &[u8], time: i64, duration: i64) -> Result<Vec<Packet>> {
        let _ = duration;
        if data.len() < self.frame_bytes {
            return Err(Error::Android(format!(
                "a frame of {} bytes for a {}×{} encoder",
                data.len(),
                self.settings.width,
                self.settings.height
            )));
        }
        // 100 ns units to µs, as MediaCodec keeps the time.
        let pts = (time.max(0) / 10) as u64;
        let frame = &data[..self.frame_bytes];
        let mut out = Vec::new();
        for _ in 0..TRIES {
            let mut sent = false;
            match self.codec.dequeue_input_buffer(Duration::from_millis(10)) {
                Ok(DequeuedInputBufferResult::Buffer(mut b)) => {
                    let buf = b.buffer_mut();
                    if buf.len() < self.frame_bytes {
                        return Err(Error::Android(format!(
                            "the encoder's input buffer holds {} bytes, less than a frame's {}",
                            buf.len(),
                            self.frame_bytes
                        )));
                    }
                    for (d, s) in buf[..self.frame_bytes].iter_mut().zip(frame.iter()) {
                        d.write(*s);
                    }
                    self.codec
                        .queue_input_buffer(b, 0, self.frame_bytes, pts, 0)
                        .map_err(|e| {
                            Error::Android(format!("the encoder refused a frame: {e:?}"))
                        })?;
                    sent = true;
                }
                Ok(DequeuedInputBufferResult::TryAgainLater) => {}
                Err(e) => {
                    return Err(Error::Android(format!(
                        "the encoder stopped answering: {e:?}"
                    )));
                }
            }
            self.pull(&mut out, 0, 0)?;
            self.take_csd();
            if sent {
                return Ok(out);
            }
        }
        Err(Error::Android("the encoder stopped taking frames".into()))
    }

    /// Ends the stream: the packets still inside the encoder.
    pub fn finish(&mut self) -> Result<Vec<Packet>> {
        let mut out = Vec::new();
        // An empty input with the end flag (signalEndOfInputStream is for
        // the encoders fed through a surface).
        for _ in 0..TRIES {
            match self.codec.dequeue_input_buffer(Duration::from_millis(10)) {
                Ok(DequeuedInputBufferResult::Buffer(b)) => {
                    self.codec
                        .queue_input_buffer(b, 0, 0, 0, FLAG_END_OF_STREAM)
                        .map_err(|e| Error::Android(format!("the encoder would not end: {e:?}")))?;
                    break;
                }
                Ok(DequeuedInputBufferResult::TryAgainLater) => {
                    self.pull(&mut out, 0, 5)?;
                }
                Err(e) => {
                    return Err(Error::Android(format!(
                        "the encoder stopped answering: {e:?}"
                    )));
                }
            }
        }
        // What is still inside, until the end comes out (five
        // milliseconds at a time, ten seconds at the most).
        for _ in 0..2 * TRIES {
            if self.pull(&mut out, 0, 5)? {
                break;
            }
        }
        self.take_csd();
        Ok(out)
    }

    /// Reads one of the encoder's ready outputs into `out` (`wait` in
    /// milliseconds, `duration` per packet in 100 ns units); `true` when
    /// the end of the stream came out.
    fn pull(&mut self, out: &mut Vec<Packet>, duration: i64, wait: u64) -> Result<bool> {
        match self
            .codec
            .dequeue_output_buffer(Duration::from_millis(wait))
        {
            Ok(DequeuedOutputBufferInfoResult::Buffer(b)) => {
                let info = b.info();
                let (flags, pts) = (info.flags(), info.presentation_time_us());
                let (off, size) = (info.offset().max(0) as usize, info.size().max(0) as usize);
                let end = flags & FLAG_END_OF_STREAM != 0;
                if flags & FLAG_CODEC_CONFIG != 0 {
                    // The parameter sets: kept for `sequence_header`, not
                    // given on as a packet (the MP4 writer takes them
                    // apart and builds the avcC box itself).
                    if self.csd.is_none() {
                        self.csd = Some(b.buffer()[off..off + size].to_vec());
                    }
                } else if size > 0 {
                    out.push(Packet {
                        data: b.buffer()[off..off + size].to_vec(),
                        // µs back to 100 ns units.
                        time: pts * 10,
                        duration,
                        decode_time: None,
                        keyframe: flags & FLAG_KEY_FRAME != 0,
                    });
                }
                self.codec
                    .release_output_buffer(b, false)
                    .map_err(|e| Error::Android(format!("a packet was lost: {e:?}")))?;
                Ok(end)
            }
            Ok(DequeuedOutputBufferInfoResult::TryAgainLater) => Ok(false),
            // The output format changed: the parameter sets often come
            // only here, as the format's "csd-0", never as a buffer —
            // read them before the buffers that follow.
            Ok(_) => {
                self.take_csd();
                Ok(false)
            }
            Err(e) => Err(Error::Android(format!(
                "the encoder stopped answering: {e:?}"
            ))),
        }
    }
}

/// An audio encoder of the phone: AAC from MediaCodec, fed interleaved
/// floats, as Media Foundation's is.
pub struct AudioEncoder {
    codec: MediaCodec,
    settings: AudioEncoderSettings,
    name: String,
    /// The decoder configuration the encoder gave (AAC's
    /// AudioSpecificConfig), which the MP4 writer puts in the file.
    csd: Vec<u8>,
    /// The frames fed so far, for the packets' times.
    sent: i64,
}

// SAFETY: as for [`VideoEncoder`].
unsafe impl Send for AudioEncoder {}

impl std::fmt::Debug for AudioEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioEncoder")
            .field("name", &self.name)
            .field("settings", &self.settings)
            .finish()
    }
}

impl Drop for AudioEncoder {
    fn drop(&mut self) {
        // As the video one: stopped before its delete, the codec's
        // session freed for the render after it.
        let _ = self.codec.stop();
    }
}

impl AudioEncoder {
    pub fn new(s: AudioEncoderSettings) -> Result<AudioEncoder> {
        if s.codec != Codec::Aac {
            return Err(Error::Android(format!(
                "MediaCodec has no {s:?} audio encoder"
            )));
        }
        let Some(codec) = MediaCodec::from_encoder_type("audio/mp4a-latm") else {
            return Err(Error::Android("this phone has no AAC encoder".into()));
        };
        let name = encoder_name("audio/mp4a-latm").to_owned();
        let mut f = MediaFormat::new();
        f.set_str("mime", "audio/mp4a-latm");
        f.set_i32("sample-rate", s.sample_rate as i32);
        f.set_i32("channel-count", s.channels as i32);
        f.set_i32("bitrate", s.bitrate as i32);
        // AAC-LC, as the phones' files are.
        f.set_i32("aac-profile", 0);
        codec
            .configure(&f, None, MediaCodecDirection::Encoder)
            .map_err(|e| {
                Error::Android(format!(
                    "the {name} encoder would not take {} Hz, {} channels: {e:?}",
                    s.sample_rate, s.channels
                ))
            })?;
        codec
            .start()
            .map_err(|e| Error::Android(format!("the {name} encoder would not start: {e:?}")))?;
        Ok(AudioEncoder {
            codec,
            settings: s,
            name,
            csd: Vec::new(),
            sent: 0,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The decoder configuration: AAC's AudioSpecificConfig.
    pub fn config(&self) -> &[u8] {
        &self.csd
    }

    /// The bit rate asked for.
    pub fn bitrate(&self) -> u32 {
        self.settings.bitrate
    }

    /// Encodes interleaved samples; returns the packets that are ready.
    pub fn encode(&mut self, interleaved: &[f32]) -> Result<Vec<Packet>> {
        if interleaved.is_empty() {
            return Ok(Vec::new());
        }
        let ch = self.settings.channels.max(1) as usize;
        let mut pcm = Vec::with_capacity(interleaved.len() * 2);
        for &v in interleaved {
            pcm.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32_767.0).round() as i16).to_le_bytes());
        }
        let block = ch * 2;
        let rate = self.settings.sample_rate.max(1) as i64;
        // One packet of AAC carries 1024 frames.
        let duration = 1024 * HNS / rate;
        let mut out = Vec::new();
        // The encoder's input buffers take so much at once: fed a chunk
        // at a time, each at its own time.
        let mut at = 0;
        while at < pcm.len() {
            let mut given = false;
            for _ in 0..TRIES {
                match self.codec.dequeue_input_buffer(Duration::from_millis(10)) {
                    Ok(DequeuedInputBufferResult::Buffer(mut b)) => {
                        let buf = b.buffer_mut();
                        // Whole frames only: the room rounded down to one.
                        let room = buf.len() / block * block;
                        let take = room.min(pcm.len() - at) / block * block;
                        if take == 0 {
                            return Err(Error::Android(
                                "the encoder's input buffers hold no frame".into(),
                            ));
                        }
                        for (d, s) in buf[..take].iter_mut().zip(pcm[at..at + take].iter()) {
                            d.write(*s);
                        }
                        let frames = (take / block) as i64;
                        let time = (self.sent * 1_000_000 / rate).max(0) as u64;
                        self.codec
                            .queue_input_buffer(b, 0, take, time, 0)
                            .map_err(|e| {
                                Error::Android(format!("the encoder refused sound: {e:?}"))
                            })?;
                        self.sent += frames;
                        at += take;
                        given = true;
                        break;
                    }
                    Ok(DequeuedInputBufferResult::TryAgainLater) => {}
                    Err(e) => {
                        return Err(Error::Android(format!(
                            "the encoder stopped answering: {e:?}"
                        )));
                    }
                }
                self.pull(&mut out, duration, 0)?;
            }
            if !given {
                return Err(Error::Android("the encoder stopped taking sound".into()));
            }
            self.pull(&mut out, duration, 0)?;
        }
        Ok(out)
    }

    /// Ends the stream: the packets still inside the encoder, and the
    /// decoder configuration if it has not come yet.
    pub fn finish(&mut self) -> Result<Vec<Packet>> {
        let rate = self.settings.sample_rate.max(1) as i64;
        let duration = 1024 * HNS / rate;
        let mut out = Vec::new();
        for _ in 0..TRIES {
            match self.codec.dequeue_input_buffer(Duration::from_millis(10)) {
                Ok(DequeuedInputBufferResult::Buffer(b)) => {
                    self.codec
                        .queue_input_buffer(b, 0, 0, 0, FLAG_END_OF_STREAM)
                        .map_err(|e| Error::Android(format!("the encoder would not end: {e:?}")))?;
                    break;
                }
                Ok(DequeuedInputBufferResult::TryAgainLater) => {
                    self.pull(&mut out, duration, 5)?;
                }
                Err(e) => {
                    return Err(Error::Android(format!(
                        "the encoder stopped answering: {e:?}"
                    )));
                }
            }
        }
        for _ in 0..2 * TRIES {
            if self.pull(&mut out, duration, 5)? {
                break;
            }
        }
        if self.csd.is_empty() {
            self.csd = self
                .codec
                .output_format()
                .buffer("csd-0")
                .unwrap_or_default()
                .to_vec();
        }
        Ok(out)
    }

    /// Reads one of the encoder's ready outputs into `out` (`wait` in
    /// milliseconds, `duration` per packet in 100 ns units); `true` when
    /// the end of the stream came out.
    fn pull(&mut self, out: &mut Vec<Packet>, duration: i64, wait: u64) -> Result<bool> {
        match self
            .codec
            .dequeue_output_buffer(Duration::from_millis(wait))
        {
            Ok(DequeuedOutputBufferInfoResult::Buffer(b)) => {
                let info = b.info();
                let (flags, pts) = (info.flags(), info.presentation_time_us());
                let (off, size) = (info.offset().max(0) as usize, info.size().max(0) as usize);
                let end = flags & FLAG_END_OF_STREAM != 0;
                if flags & FLAG_CODEC_CONFIG != 0 {
                    // The AudioSpecificConfig, kept for `config`.
                    if self.csd.is_empty() {
                        self.csd = b.buffer()[off..off + size].to_vec();
                    }
                } else if size > 0 {
                    out.push(Packet {
                        data: b.buffer()[off..off + size].to_vec(),
                        time: pts * 10,
                        duration,
                        decode_time: None,
                        keyframe: false,
                    });
                }
                self.codec
                    .release_output_buffer(b, false)
                    .map_err(|e| Error::Android(format!("a packet was lost: {e:?}")))?;
                Ok(end)
            }
            Ok(DequeuedOutputBufferInfoResult::TryAgainLater) => Ok(false),
            Ok(_) => Ok(false),
            Err(e) => Err(Error::Android(format!(
                "the encoder stopped answering: {e:?}"
            ))),
        }
    }
}
