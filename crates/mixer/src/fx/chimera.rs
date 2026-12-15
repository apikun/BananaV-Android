//! Chimera Voice: CHIMERA's physical-modelling voice (vendored under its
//! MIT license, `crates/chimera-voice`), sung by whatever plays through
//! it: the sound's fundamental leads the folds' and the sound's level
//! breathes for it, so a hum in, a simulated airway out.

use bv_chimera::analysis::pitch::{YinOpts, yin_pitch};
use bv_chimera::anatomy::human::BodyMix;
use bv_chimera::voice::human_voice::{HumanVoice, SourcePatch, oversample_for};
use bv_timeline::audio_fx::chimera_voice;

use super::Own;

/// The pitch is looked for in the last `WINDOW` samples of the sound:
/// under 70 Hz it wants more than a phone gives, over it the YIN's work
/// stays cheap enough to run a block at a time.
const WINDOW: usize = 1024;

/// A f0 the YIN may hand back but a voice should not hold.
const F0_FLOOR: f64 = 60.0;
const F0_CEILING: f64 = 700.0;

pub(crate) struct ChimeraVoice {
    rate: u32,
    voice: HumanVoice,
    /// The airway's build: 0 male, 1 female, 2 child. The tubes are its
    /// size, so a change rebuilds the voice.
    body: u32,
    /// The last values, what the sliders and the automation last asked.
    p: [f32; 11],
    /// The sound's last `WINDOW` samples, mono, newest at `ring_pos`.
    ring: Vec<f64>,
    ring_pos: usize,
    ring_fill: usize,
    /// The frame handed the YIN, oldest first.
    work: Vec<f64>,
    /// The sound's level, smoothed: fast on the attack, slow on the
    /// release, so syllables hold together.
    env: f32,
    /// How far the breath gate opens, smoothed the same way.
    gate: f32,
    /// The sound's last found f0 (Hz). It stays while the sound turns
    /// noisy — the gate closes instead — so a syllable's end does not
    /// squeak into its neighbour's octave.
    f0: f64,
    /// The voice's render, one mono copy mixed into every channel.
    scratch: Vec<f32>,
}

fn build_voice(rate: u32, body: u32) -> HumanVoice {
    let mix = match body {
        1 => BodyMix::FEMALE,
        2 => BodyMix::CHILD,
        _ => BodyMix::MALE,
    };
    HumanVoice::new(rate as f64, mix.body(), oversample_for(rate as f64))
}

impl ChimeraVoice {
    pub(crate) fn new(rate: u32, params: &[f32]) -> ChimeraVoice {
        let mut p = [0.0; 11];
        for (i, v) in p.iter_mut().enumerate() {
            *v = params
                .get(i)
                .copied()
                .unwrap_or(chimera_voice::PARAMS[i].default);
        }
        let body = p[chimera_voice::VOICE].clamp(0.0, 2.0) as u32;
        ChimeraVoice {
            rate,
            voice: build_voice(rate, body),
            body,
            p,
            ring: vec![0.0; WINDOW],
            ring_pos: 0,
            ring_fill: 0,
            work: vec![0.0; WINDOW],
            env: 0.0,
            gate: 0.0,
            f0: 110.0,
            scratch: Vec::new(),
        }
    }
}

impl std::fmt::Debug for ChimeraVoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChimeraVoice")
            .field("rate", &self.rate)
            .field("body", &self.body)
            .field("p", &self.p)
            .field("env", &self.env)
            .field("gate", &self.gate)
            .field("f0", &self.f0)
            .finish_non_exhaustive()
    }
}

impl Own for ChimeraVoice {
    fn set(&mut self, params: &[f32]) {
        for (i, v) in self.p.iter_mut().enumerate() {
            if let Some(x) = params.get(i) {
                *v = *x;
            }
        }
        let want = self.p[chimera_voice::VOICE].clamp(0.0, 2.0) as u32;
        if want != self.body {
            self.voice = build_voice(self.rate, want);
            self.body = want;
        }
    }

    fn process(&mut self, channels: &mut [Vec<f32>]) {
        let n = channels.first().map_or(0, |c| c.len());
        if n == 0 || channels.is_empty() {
            return;
        }
        let mix = self.p[chimera_voice::MIX].clamp(0.0, 1.0);
        if mix <= 0.0 {
            // Nobody wants the voice: the sound passes untouched, and the
            // synthesis' work stays out of the phone's way.
            return;
        }

        // The sound into the ring, one mono sample each, and its level
        // taken while it goes.
        let mut sum = 0.0f64;
        for i in 0..n {
            let mut s = 0.0f64;
            for ch in channels.iter() {
                let x = ch[i];
                s += if x.is_finite() { x as f64 } else { 0.0 };
            }
            let m = s / channels.len() as f64;
            self.ring[self.ring_pos] = m;
            self.ring_pos += 1;
            if self.ring_pos == WINDOW {
                self.ring_pos = 0;
            }
            sum += m * m;
        }
        if self.ring_fill < WINDOW {
            self.ring_fill = (self.ring_fill + n).min(WINDOW);
        }
        let rms = (sum / n as f64).sqrt() as f32;
        let follow = if rms > self.env { 0.5 } else { 0.12 };
        self.env += follow * (rms - self.env);

        // The sound's f0, one YIN a block, only while there is something
        // to look at.
        let threshold = self.p[chimera_voice::THRESHOLD].clamp(0.001, 0.5);
        if self.ring_fill == WINDOW && self.env > threshold * 0.5 {
            let (head, tail) = self.ring.split_at(self.ring_pos);
            self.work[..tail.len()].copy_from_slice(tail);
            self.work[tail.len()..].copy_from_slice(head);
            let found = yin_pitch(
                &self.work,
                self.rate as f64,
                YinOpts {
                    min_f0: Some(55.0),
                    max_f0: Some(700.0),
                    threshold: Some(0.2),
                },
            );
            if found.f0 > 0.0 && found.aperiodicity < 0.35 {
                self.f0 = found.f0.clamp(F0_FLOOR, F0_CEILING);
            }
        }

        // The sound's level breathes for the voice: over the threshold the
        // gate opens by the sensitivity, under it the folds rest. The
        // engine ramps the pressure itself; this only keeps the opening
        // from jumping between blocks.
        let sens = self.p[chimera_voice::SENSITIVITY].clamp(0.0, 1.0);
        let open = if self.env > threshold {
            (sens * 1.25 * ((self.env - threshold) / (threshold * 4.0 + 0.02)).min(1.0))
                .clamp(0.0, 1.2)
        } else {
            0.0
        };
        let k = if open > self.gate { 0.55 } else { 0.16 };
        self.gate += k * (open - self.gate);
        self.voice.set_gate(self.gate as f64);

        self.voice.set_source(&SourcePatch {
            f0: Some(self.f0 * self.p[chimera_voice::SHIFT].clamp(0.25, 4.0) as f64),
            glide: Some(self.p[chimera_voice::GLIDE].clamp(0.01, 0.5) as f64),
            pressure: Some(self.p[chimera_voice::PRESSURE].clamp(3.0, 14.0) as f64),
            breathiness: Some(self.p[chimera_voice::BREATHINESS].clamp(0.0, 1.0) as f64),
            tension: Some(self.p[chimera_voice::TENSION].clamp(0.0, 1.0) as f64),
            vibrato_depth: Some(self.p[chimera_voice::VIBRATO].clamp(0.0, 1.0) as f64),
            brightness: Some(self.p[chimera_voice::BRIGHTNESS].clamp(0.0, 1.0) as f64),
            ..Default::default()
        });

        if self.scratch.len() != n {
            self.scratch.resize(n, 0.0);
        }
        self.voice.render(&mut self.scratch);
        if self.scratch.iter().any(|v| !v.is_finite()) {
            // The airway blew up (it can at rates far under its own): its
            // state keeps the damage, so silence this block and rebuild
            // the voice whole.
            self.scratch.fill(0.0);
            self.voice = build_voice(self.rate, self.body);
        }

        let dry = 1.0 - mix;
        for ch in channels.iter_mut() {
            for (o, v) in ch.iter_mut().zip(self.scratch.iter()) {
                *o = *o * dry + v * mix;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChimeraVoice;
    use crate::fx::Own;
    use bv_timeline::{Effect, EffectKind};

    const RATE: f32 = 48_000.0;

    /// A hum in, a voice out: a pitched tone's second of it leaves the
    /// effect loud, its pitch found and the gate open.
    #[test]
    fn sings_a_pitched_tone() {
        let e = Effect::new(EffectKind::ChimeraVoice);
        let mut fx = ChimeraVoice::new(48_000, &e.params);
        let mut energy = 0.0f32;
        for step in 0..64 {
            let mut channels = vec![vec![0.0f32; 1024]];
            for (i, s) in channels[0].iter_mut().enumerate() {
                let t = ((step * 1024 + i) as f32) / RATE;
                *s = 0.3 * (2.0 * std::f32::consts::PI * 220.0 * t).sin();
            }
            fx.process(&mut channels);
            for s in &channels[0] {
                energy += s.abs();
            }
        }
        assert!(energy > 500.0, "the voice stayed quiet: {energy}");
    }

    /// Silence in, silence out: the gate never opens, the folds rest, and
    /// the effect hands the quiet through instead of a hum of its own.
    #[test]
    fn lets_silence_through() {
        let e = Effect::new(EffectKind::ChimeraVoice);
        let mut fx = ChimeraVoice::new(48_000, &e.params);
        let mut energy = 0.0f32;
        for _ in 0..64 {
            let mut channels = vec![vec![0.0f32; 1024]];
            fx.process(&mut channels);
            for s in &channels[0] {
                energy += s.abs();
            }
        }
        assert!(energy < 1.0, "the voice hummed on silence: {energy}");
    }
}
