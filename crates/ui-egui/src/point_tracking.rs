//! The Tracker effect's points followed (its Track button, BananaV's
//! extension beside the mask's): the points are read where they lie, the
//! engine follows each by its box of pixels — forward, backward or both
//! ways, at Balanced or High Precision — and what it found becomes
//! keyframes, every Keyframe Interval frames, of the points themselves,
//! with their anchors set where they started, so the stabilize, the match
//! move and the corner pin work from them. One undo for a run; the status
//! bar shows how far it is, with Cancel.

use bv_core::Tick;
use bv_engine::plugins::EffectKey;
use bv_engine::track::Precision;
use bv_timeline::scene::FxOwner;
use bv_timeline::{ClipId, KeyCurve, PluginKey, PluginParam, PluginValue};

use crate::app::BananaApp;
use crate::egui;
use crate::i18n::tr;
use crate::mask_tracking::MaskTrackAsk;
use crate::motion_tracking::values_at;

/// A tracker's points being followed.
#[derive(Debug)]
pub(crate) struct PointTracking {
    key: EffectKey,
    clip: ClipId,
    /// The points followed, by their parameter's name, in the order of the
    /// request.
    names: Vec<String>,
    interval: i64,
    from: Tick,
    /// What was found so far: when (from the event's start) and where each
    /// point had gone (0–1 of the frame from its top left).
    found: Vec<(Tick, Vec<[f32; 2]>)>,
    done: f32,
}

impl BananaApp {
    /// A tracker's Track asked for: the points read, their anchors set, the
    /// engine sent after them.
    pub(crate) fn start_point_tracking(&mut self, ask: MaskTrackAsk) {
        let FxOwner::Event(clip) = ask.key.owner else {
            self.notify(tr("Points are tracked in an event's effects."));
            return;
        };
        let words: Vec<&str> = ask.spec.split_whitespace().collect();
        let [
            tag,
            p1,
            p2,
            p3,
            p4,
            u1,
            u2,
            u3,
            u4,
            pattern,
            search,
            metric,
            recenter,
            precision,
            direction,
            interval,
        ] = words[..]
        else {
            return;
        };
        if tag != "points" {
            return;
        }
        let names = [p1, p2, p3, p4];
        let uses = [u1, u2, u3, u4];
        let Some(c) = self.project().clip(clip).cloned() else {
            return;
        };
        let Some(fx) = c
            .effects
            .get(ask.key.index)
            .and_then(|e| e.plugin.as_deref())
            .filter(|f| f.id == ask.key.id)
            .cloned()
        else {
            return;
        };
        let s = &self.project().settings;
        let rate = s.frame_rate;
        let from = (rate.frame_start(rate.frame_at(self.cursor)) - c.start)
            .clamp(Tick::ZERO, (c.duration - Tick(1)).max(Tick::ZERO));
        let value = |name: &str| {
            ask.params.get(name).and_then(|p| match &p.value {
                PluginValue::Num(v) => v.first().copied(),
                _ => None,
            })
        };
        let choice = |name: &str, default: f64| value(name).unwrap_or(default).round() as i64;
        // The points, as the tracker's pictures have them (0–1 of the
        // frame, y down), the ones switched on only, each with its anchor's
        // name.
        let values = values_at(&fx, from, rate);
        let point_at = |name: &str| -> Option<[f32; 2]> {
            values
                .iter()
                .find(|(n, _)| n == name)
                .and_then(|(_, v)| match v {
                    bv_ofx::Value::Num(v) if v.len() >= 2 => {
                        Some([v[0] as f32, 1.0 - v[1] as f32])
                    }
                    _ => None,
                })
        };
        let mut points = Vec::new();
        let mut found_names = Vec::new();
        let mut anchors = Vec::new();
        for (i, (name, use_it)) in names.iter().zip(uses).enumerate() {
            let on = value(use_it).unwrap_or(if i == 0 { 1.0 } else { 0.0 }) >= 0.5;
            if !on {
                continue;
            }
            let Some(at) = point_at(name) else {
                continue;
            };
            points.push(at);
            found_names.push(name.to_string());
            anchors.push((name.to_string(), format!("anchor{}", i + 1), at));
        }
        if points.is_empty() {
            self.notify(tr("No point is switched on to track."));
            return;
        }
        // The tracking picture is the precision's width; the pattern and
        // the search are percents of the frame's height.
        let wide = if choice(precision, 0.0) >= 1 {
            Precision::Accurate
        } else {
            Precision::Balanced
        };
        let w = wide.width().min(s.width.max(1)) as f64;
        let h = w * s.height.max(1) as f64 / s.width.max(1) as f64;
        let half = |name: &str, default: f64| -> f32 {
            (value(name).unwrap_or(default) / 100.0 * h / 2.0).max(2.0) as f32
        };
        let started = self
            .engine
            .start_point_tracking(bv_engine::PointTrackRequest {
                clip,
                from,
                direction: match choice(direction, 2.0) {
                    1 => bv_engine::TrackDirection::Backward,
                    0 => bv_engine::TrackDirection::Forward,
                    _ => bv_engine::TrackDirection::Both,
                },
                points,
                pattern: half(pattern, 2.0),
                search: half(search, 4.0),
                metric: choice(metric, 2.0).clamp(0, 2) as usize,
                recenter: choice(recenter, 0.0) >= 1,
                precision: wide,
            });
        if !started {
            return;
        }
        // The anchors set where the points started: the stabilize, the
        // match move and the corner pin work from these.
        let key = ask.key.clone();
        self.modify(|p| {
            let Some(fx) = p
                .clip_mut(clip)
                .and_then(|c| c.effects.get_mut(key.index))
                .and_then(|e| e.plugin.as_deref_mut())
                .filter(|f| f.id == key.id)
            else {
                return;
            };
            for (_, anchor, at) in &anchors {
                let a = fx
                    .params
                    .entry(anchor.clone())
                    .or_insert_with(|| PluginParam {
                        value: PluginValue::Num(Vec::new()),
                        keys: Vec::new(),
                    });
                a.value = PluginValue::Num(vec![f64::from(at[0]), 1.0 - f64::from(at[1])]);
                a.keys.clear();
            }
        });
        self.motion.status = Some(tr("Tracking…").to_string());
        self.point_tracking = Some(PointTracking {
            key: ask.key,
            clip,
            names: found_names,
            interval: choice(interval, 1.0).max(1),
            from,
            found: Vec::new(),
            done: 0.0,
        });
    }

    /// Each frame: a tracker's points followed, what it found kept, and
    /// how it ended.
    pub(crate) fn follow_point_tracking(&mut self) {
        if self.point_tracking.is_none() {
            return;
        }
        let Some(t) = self.engine.tracking() else {
            self.point_tracking = None;
            return;
        };
        if !t.point_keys.is_empty()
            && let Some(pt) = self.point_tracking.as_mut()
        {
            pt.found.extend(t.point_keys.iter().cloned());
            pt.done = t.done;
        }
        if t.finished {
            let Some(pt) = self.point_tracking.take() else {
                return;
            };
            self.keep_point_keys(pt);
            self.notify(match t.lost {
                Some(l) => tr(l.text()).to_string(),
                None => tr("The points were tracked.").to_string(),
            });
        }
    }

    /// What the tracking found as the points' keyframes, every Keyframe
    /// Interval frames from where it started (and its ends), those of the
    /// span it covered taking the place of the ones there (one undo).
    fn keep_point_keys(&mut self, pt: PointTracking) {
        let rate = self.frame_rate();
        let keys = &pt.found;
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
            return;
        };
        let (lo, hi) = (first.0, last.0);
        let from = rate.frame_at(pt.from);
        let mut made: Vec<(String, Vec<PluginKey>)> = Vec::new();
        for (at, points) in keys {
            let n = rate.frame_at(*at) - from;
            if n % pt.interval != 0 && *at != lo && *at != hi {
                continue;
            }
            for (i, name) in pt.names.iter().enumerate() {
                let Some(p) = points.get(i) else {
                    continue;
                };
                let key = PluginKey::new(
                    *at,
                    PluginValue::Num(vec![f64::from(p[0]), 1.0 - f64::from(p[1])]),
                    KeyCurve::Linear,
                );
                match made.iter_mut().find(|(n, _)| n == name) {
                    Some((_, keys)) => keys.push(key),
                    None => made.push((name.clone(), vec![key])),
                }
            }
        }
        let key = pt.key.clone();
        self.modify(|p| {
            let Some(fx) = p
                .clip_mut(pt.clip)
                .and_then(|c| c.effects.get_mut(key.index))
                .and_then(|e| e.plugin.as_deref_mut())
                .filter(|f| f.id == key.id)
            else {
                return;
            };
            for (name, keys) in &made {
                let param = fx
                    .params
                    .entry(name.clone())
                    .or_insert_with(|| PluginParam {
                        value: PluginValue::Num(
                            keys.first()
                                .and_then(|k| match &k.value {
                                    PluginValue::Num(v) => Some(v.clone()),
                                    _ => None,
                                })
                                .unwrap_or_default(),
                        ),
                        keys: Vec::new(),
                    });
                param.keys.retain(|x| x.at < lo || x.at > hi);
                param.keys.extend(keys.iter().cloned());
                param.keys.sort_by_key(|x| x.at);
            }
        });
    }
}

/// A tracker's points in the status bar: how far, with Cancel.
pub(crate) fn status(app: &mut BananaApp, ui: &mut egui::Ui) {
    let Some(done) = app.point_tracking.as_ref().map(|p| p.done) else {
        return;
    };
    if ui.button(tr("Cancel")).clicked() {
        app.engine.cancel_tracking();
        app.point_tracking = None;
        return;
    }
    ui.add(
        egui::ProgressBar::new(done)
            .desired_width(200.0)
            .show_percentage(),
    );
    ui.label(tr("Tracking the points…"));
    ui.separator();
}

#[cfg(test)]
mod tests {
    /// The spec's words, as the effect's button carries them.
    #[test]
    fn the_spec_is_read_as_it_is_carried() {
        let spec = "points p1 p2 p3 p4 use1 use2 use3 use4 trackPattern trackSearch trackMetric trackRecenter trackPrecision trackDirection trackInterval";
        let words: Vec<&str> = spec.split_whitespace().collect();
        assert_eq!(words.len(), 16, "{words:?}");
        assert_eq!(words[0], "points");
        assert_eq!(words[9], "trackPattern");
        assert_eq!(words[15], "trackInterval");
    }
}
