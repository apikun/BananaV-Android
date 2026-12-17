//! Emits the `bananav-cli run` script: a JSON array of
//! `{"tool": …, "arguments": …}` steps that builds the whole project.
//!
//! Tool names, argument names and value shapes follow BananaV's agent tools
//! (`crates/ui-egui/src/agents/tools/`): `new_project`, `add_track`,
//! `import_media`, `add_event`, `add_generated_media`, `add_marker`,
//! `patch_project`, `save_project`. Model times inside `patch_project` are
//! ticks (254,016,000,000 a second); tool arguments are timeline seconds.
//!
//! A run script cannot pass ids from one step to the next, so the script
//! relies on BananaV's deterministic id allocation instead: a blank agent
//! project's counter starts at 3, the six `add_track` steps take ids 3–8,
//! and the seven imported files take ids 9–15, in the paths' order. The
//! `--exec` mode of this crate does not trust that: it runs the script in
//! two phases and reads the media ids the program printed back.

use crate::edit::{
    self, BOUNDARIES, CHIP_LOCATION, CHIP_SIZE, CHIP_TEXT, FRAME_RATE, HEADLINE_FONT,
    HEADLINE_LOCATION, HEADLINE_SIZE, PROJECT_HEIGHT, PROJECT_WIDTH, RED, SAMPLE_RATE, SEGMENTS,
    WHITE,
};
use serde_json::{json, Value};

/// The tracks the project is made of, top (index 0) to bottom. The bands
/// composite over the base picture (`Source Alpha` is the default), the
/// riding headline rides above both bands, and the static lower third sits
/// under the bands so the next wipe covers it.
pub const TRACKS: [(&str, &str); 6] = [
    ("video", "Wipe titles"),
    ("video", "Wipe red"),
    ("video", "Wipe white"),
    ("video", "Lower thirds"),
    ("video", "Video 1"),
    ("audio", "Audio 1"),
];

pub const TRACK_WIPE_TITLES: usize = 0;
pub const TRACK_WIPE_RED: usize = 1;
pub const TRACK_WIPE_WHITE: usize = 2;
pub const TRACK_LOWER_THIRDS: usize = 3;
pub const TRACK_BASE_VIDEO: usize = 4;

/// The ids `import_media` hands out when the steps before it are the six
/// `add_track`s of [`TRACKS`] and the project came from `new_project`.
pub const FIRST_MEDIA_ID: i64 = TRACKS.len() as i64 + 3;

/// A Titles & Text event's arguments: the text plus the lower third's look.
fn title_values(title: &str, chip: bool) -> Value {
    if chip {
        json!({
            "text": CHIP_TEXT,
            "size": CHIP_SIZE,
            "bold": true,
            "anchor": "Top Left",
            "location": CHIP_LOCATION,
            "textColor": "#ffffff",
            "background": RED,
            "fitBackgroundColor": true,
        })
    } else {
        json!({
            "text": title,
            "font": HEADLINE_FONT,
            "size": HEADLINE_SIZE,
            "anchor": "Top Left",
            "location": HEADLINE_LOCATION,
            "textColor": "#ffffff",
        })
    }
}

/// One `add_generated_media` step for a Titles & Text event.
fn title_step(title: &str, chip: bool, track: usize, window: (f64, f64)) -> Value {
    json!({
        "tool": "add_generated_media",
        "arguments": {
            "generator": "org.bananav.TitlesText",
            "values": title_values(title, chip),
            "track": track,
            "at": round3(edit::timeline(window.0)),
            "length": round3(edit::timeline(window.1) - edit::timeline(window.0)),
        }
    })
}

/// One `add_generated_media` step for a full-frame band of one color.
fn band_step(color: &str, track: usize, window: (f64, f64)) -> Value {
    json!({
        "tool": "add_generated_media",
        "arguments": {
            "generator": "org.bananav.SolidColor",
            "values": {"color": color},
            "track": track,
            "at": round3(edit::timeline(window.0)),
            "length": round3(edit::timeline(window.1) - edit::timeline(window.0)),
        }
    })
}

/// One `add_event` step: a story's clip on the base video track; its sound
/// falls through to the audio track. `at` is a recording second, `length` a
/// duration — the timeline offset applies only to the position.
fn base_event_step(media_id: i64, at: f64, length: f64) -> Value {
    json!({
        "tool": "add_event",
        "arguments": {
            "media": media_id,
            "at": round3(edit::timeline(at)),
            "track": TRACK_BASE_VIDEO,
            "length": round3(length),
        }
    })
}

/// The `Transform` a motion key holds.
fn transform(y: f64) -> Value {
    json!({
        "x": 0.0, "y": y, "scale": 1.0, "rotation_deg": 0.0,
        "crop_left": 0.0, "crop_right": 0.0, "crop_top": 0.0, "crop_bottom": 0.0,
        "flip_h": false, "flip_v": false, "stretch": 1.0,
    })
}

/// The `TrackMotion` a band or riding-headline track carries: identity
/// framing plus the keyframes (times in ticks on the timeline).
fn motion(keys: &[(f64, f64, &str)]) -> Value {
    let keys: Vec<Value> = keys
        .iter()
        .map(|(at, y, curve)| {
            json!({
                "at": edit::ticks(*at),
                "value": transform(*y),
                "curve": curve,
                "smoothness": 0.0,
            })
        })
        .collect();
    json!({
        "transform": transform(0.0),
        "shadow": {"on": false, "look": {"x": 0.012, "y": -0.02, "size": 1.0, "blur": 0.3,
            "intensity": 0.7, "color": [0.0, 0.0, 0.0, 1.0]}},
        "glow": {"on": false, "look": {"x": 0.0, "y": 0.0, "size": 1.0, "blur": 0.4,
            "intensity": 0.8, "color": [1.0, 1.0, 1.0, 1.0]}},
        "keys": keys,
    })
}

/// The one `patch_project` step: Track Motion on the three moving tracks.
fn patch_step() -> Value {
    let mut ops = Vec::new();
    let riding = edit::riding_keys(&BOUNDARIES);
    for (track, mut keys) in [
        (TRACK_WIPE_TITLES, riding),
        (
            TRACK_WIPE_RED,
            BOUNDARIES.iter().flat_map(edit::red_keys).collect(),
        ),
        (
            TRACK_WIPE_WHITE,
            BOUNDARIES.iter().flat_map(edit::white_keys).collect(),
        ),
    ] {
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        ops.push(json!({
            "op": "add",
            "path": format!("/tracks/{track}/motion"),
            "value": motion(&keys),
        }));
    }
    json!({"tool": "patch_project", "arguments": {"patch": ops}})
}

/// The whole script. `media_paths` are the seven clips, in `SEGMENTS`' order.
pub fn build_script(media_paths: &[String]) -> Vec<Value> {
    assert_eq!(media_paths.len(), SEGMENTS.len());

    let mut steps = Vec::new();
    steps.push(json!({
        "tool": "new_project",
        "arguments": {
            "width": PROJECT_WIDTH,
            "height": PROJECT_HEIGHT,
            "frame_rate": FRAME_RATE,
            "sample_rate": SAMPLE_RATE,
        }
    }));
    for (i, (kind, name)) in TRACKS.iter().enumerate() {
        steps.push(json!({
            "tool": "add_track",
            "arguments": {"kind": kind, "index": i, "name": name}
        }));
    }
    steps.push(json!({"tool": "import_media", "arguments": {"paths": media_paths}}));

    // The lower thirds: static chip + headline per story (the studio shot
    // carries none), then the riding chip + headline per wipe.
    for (i, b) in BOUNDARIES.iter().enumerate() {
        let next = BOUNDARIES.get(i + 1).map(|n| n.red_enter);
        let window = edit::static_window(b, next);
        steps.push(title_step(b.title, true, TRACK_LOWER_THIRDS, window));
        steps.push(title_step(b.title, false, TRACK_LOWER_THIRDS, window));
    }
    for b in &BOUNDARIES {
        let window = edit::riding_window(b);
        steps.push(title_step(b.title, true, TRACK_WIPE_TITLES, window));
        steps.push(title_step(b.title, false, TRACK_WIPE_TITLES, window));
    }

    // The bands: red above white, one pair per wipe.
    for b in &BOUNDARIES {
        steps.push(band_step(RED, TRACK_WIPE_RED, edit::red_window(b)));
        steps.push(band_step(WHITE, TRACK_WIPE_WHITE, edit::white_window(b)));
    }

    // The stories themselves, butt-jointed in the recording's own timing.
    for (i, seg) in SEGMENTS.iter().enumerate() {
        steps.push(base_event_step(
            FIRST_MEDIA_ID + i as i64,
            seg.source_start,
            seg.source_end - seg.source_start,
        ));
        let name = if seg.title.is_empty() {
            seg.id
        } else {
            seg.title
        };
        steps.push(json!({
            "tool": "add_marker",
            "arguments": {"at": round3(edit::timeline(seg.source_start)), "name": name}
        }));
    }

    steps.push(patch_step());
    steps
}

/// The `save_project` step that ends an `--exec` run. Kept for callers that
/// append a save of their own; the two-phase `--exec` run saves through
/// `bananav run --save` instead.
#[allow(dead_code)]
pub fn save_step(path: &str) -> Value {
    json!({
        "tool": "save_project",
        "arguments": {"path": path, "overwrite": true}
    })
}

/// The first phase of `--exec`: just the tracks and the media, so the media
/// ids can be read from the program's output before the rest is built.
pub fn probe_steps(media_paths: &[String]) -> Vec<Value> {
    let mut steps = Vec::new();
    steps.push(json!({
        "tool": "new_project",
        "arguments": {
            "width": PROJECT_WIDTH,
            "height": PROJECT_HEIGHT,
            "frame_rate": FRAME_RATE,
            "sample_rate": SAMPLE_RATE,
        }
    }));
    for (i, (kind, name)) in TRACKS.iter().enumerate() {
        steps.push(json!({
            "tool": "add_track",
            "arguments": {"kind": kind, "index": i, "name": name}
        }));
    }
    steps.push(json!({"tool": "import_media", "arguments": {"paths": media_paths}}));
    steps
}

/// Rewrites every `add_event` step's media id from the ids `import_media`
/// really handed out (in the paths' order).
pub fn renumber_media(steps: &mut [Value], media_ids: &[i64]) -> Result<(), String> {
    let mut next = media_ids.iter();
    for step in steps.iter_mut() {
        if step["tool"] == "add_event" {
            let id = next
                .next()
                .ok_or_else(|| "more add_event steps than imported files".to_string())?;
            step["arguments"]["media"] = json!(id);
        }
    }
    Ok(())
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::SEGMENTS;

    fn media() -> Vec<String> {
        SEGMENTS
            .iter()
            .map(|s| format!("media/{}.mp4", s.id))
            .collect()
    }

    #[test]
    fn script_shape_is_the_run_format() {
        let script = build_script(&media());
        assert!(script.len() > 40);
        for step in &script {
            assert!(step.get("tool").is_some(), "every step names a tool");
            assert!(step.get("arguments").is_none_or(|a| a.is_object()));
        }
        assert_eq!(script[0]["tool"], "new_project");
        assert_eq!(script.last().unwrap()["tool"], "patch_project");
    }

    #[test]
    fn tool_arguments_match_the_schemas() {
        let script = build_script(&media());
        let known = [
            "new_project",
            "add_track",
            "import_media",
            "add_event",
            "add_generated_media",
            "add_marker",
            "patch_project",
        ];
        for step in &script {
            let tool = step["tool"].as_str().unwrap();
            assert!(known.contains(&tool), "unknown tool {tool}");
        }
        for step in script.iter().filter(|s| s["tool"] == "add_generated_media") {
            let a = &step["arguments"];
            assert!(a["generator"].is_string());
            assert!(a["values"].is_object());
            assert!(a["track"].is_i64());
            assert!(a["at"].as_f64().unwrap() >= 0.0);
            assert!(a["length"].as_f64().unwrap() > 0.0);
        }
        for step in script.iter().filter(|s| s["tool"] == "add_event") {
            let a = &step["arguments"];
            assert_eq!(a["track"], TRACK_BASE_VIDEO);
            let at = a["at"].as_f64().unwrap();
            let len = a["length"].as_f64().unwrap();
            assert!(at >= 0.0 && len > 0.0 && at + len <= edit::timeline(edit::SOURCE_END) + 1e-9);
        }
    }

    #[test]
    fn base_events_butt_joint_in_timeline_time() {
        let script = build_script(&media());
        let events: Vec<(f64, f64)> = script
            .iter()
            .filter(|s| s["tool"] == "add_event")
            .map(|s| {
                (
                    s["arguments"]["at"].as_f64().unwrap(),
                    s["arguments"]["length"].as_f64().unwrap(),
                )
            })
            .collect();
        assert_eq!(events.len(), SEGMENTS.len());
        for w in events.windows(2) {
            assert!(
                (w[0].0 + w[0].1 - w[1].0).abs() < 2e-3,
                "a gap or an overlap"
            );
        }
        assert!((events[0].0).abs() < 1e-9);
    }

    #[test]
    fn band_events_sit_on_their_tracks() {
        let script = build_script(&media());
        let mut red = 0;
        let mut white = 0;
        let mut titles = 0;
        for step in script.iter().filter(|s| s["tool"] == "add_generated_media") {
            let track = step["arguments"]["track"].as_i64().unwrap();
            match step["arguments"]["generator"].as_str().unwrap() {
                "org.bananav.SolidColor" => {
                    if track == TRACK_WIPE_RED as i64 {
                        red += 1;
                    } else if track == TRACK_WIPE_WHITE as i64 {
                        white += 1;
                    } else {
                        panic!("solid color on track {track}");
                    }
                }
                "org.bananav.TitlesText" => titles += 1,
                other => panic!("unknown generator {other}"),
            }
        }
        assert_eq!((red, white, titles), (6, 6, 24));
    }

    #[test]
    fn patch_addresses_tracks_and_carries_ticks() {
        let script = build_script(&media());
        let patch = &script.last().unwrap()["arguments"]["patch"];
        assert_eq!(patch.as_array().unwrap().len(), 3);
        for (i, op) in patch.as_array().unwrap().iter().enumerate() {
            assert_eq!(op["op"], "add");
            assert_eq!(op["path"], format!("/tracks/{i}/motion"));
            let keys = op["value"]["keys"].as_array().unwrap();
            assert!(!keys.is_empty());
            for k in keys.windows(2) {
                let a = k[0]["at"].as_i64().unwrap();
                let b = k[1]["at"].as_i64().unwrap();
                assert!(b > a, "motion keys ascend in ticks");
                assert!(a < edit::TICKS_PER_SECOND * 90);
            }
        }
    }

    #[test]
    fn renumbering_uses_the_reported_ids() {
        let mut script = build_script(&media());
        renumber_media(&mut script, &[91, 92, 93, 94, 95, 96, 97]).unwrap();
        let ids: Vec<i64> = script
            .iter()
            .filter(|s| s["tool"] == "add_event")
            .map(|s| s["arguments"]["media"].as_i64().unwrap())
            .collect();
        assert_eq!(ids, vec![91, 92, 93, 94, 95, 96, 97]);
        assert!(renumber_media(&mut script, &[1]).is_err());
    }

    #[test]
    fn probe_is_a_prefix_of_the_full_script() {
        let full = build_script(&media());
        let probe = probe_steps(&media());
        assert!(probe.len() < full.len());
        for (p, f) in probe.iter().zip(full.iter()) {
            assert_eq!(p, f);
        }
        assert_eq!(probe.last().unwrap()["tool"], "import_media");
    }
}
