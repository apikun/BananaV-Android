//! The edit plan: what the clone contains, and when.
//!
//! Every time below was measured frame by frame (25 fps) from the
//! contributor's own reference recording of the broadcast. The recording's
//! first five seconds (a "Headlines" title card) and everything from 83 s on
//! (the outro branding) stay out of the clone, so the clone's timeline is
//! the recording's time minus [`SOURCE_OFFSET`].
//!
//! The wipe that separates the stories is a two-band curtain: a full-frame
//! red band sweeps up from the bottom edge, a full-frame white band chases
//! it with a delay, and the next story is revealed underneath as the bands
//! leave through the top. The incoming headline rides the white band down to
//! the lower-third's place. `Transform::y` is in fractions of the frame and
//! positive is up (`bv_timeline::fx::Transform`: "position in fractions of
//! the project's frame, 0 = centered"), so a band fully below the screen
//! sits at `y = -1.0` and fully above it at `y = +1.0`.

/// Ticks per second, BananaV's exact time unit (`bv_core::TICKS_PER_SECOND`).
pub const TICKS_PER_SECOND: i64 = 254_016_000_000;

/// The clone follows the recording: 25 frames a second, 16:9.
pub const FRAME_RATE: f64 = 25.0;
pub const PROJECT_WIDTH: i64 = 1920;
pub const PROJECT_HEIGHT: i64 = 1080;
pub const SAMPLE_RATE: i64 = 48_000;

/// Timeline time = recording time minus this.
pub const SOURCE_OFFSET: f64 = 5.0;

/// Where the recording ends and the clone stops with it.
pub const SOURCE_END: f64 = 83.0;

/// A story of the recap: its headline (the text the user edits) and the
/// part of the recording that plays behind it.
pub struct Segment {
    pub id: &'static str,
    /// The lower-third headline. Empty on the studio shot: it carries no
    /// lower third.
    pub title: &'static str,
    /// The clip's first/last recording second. Cuts run 0.05 s short of the
    /// next wipe's red band so a butt-jointed event never shows a frame of
    /// the next story before its bands arrive.
    pub source_start: f64,
    pub source_end: f64,
}

pub const SEGMENTS: [Segment; 7] = [
    Segment {
        id: "studio",
        title: "",
        source_start: 5.00,
        source_end: 9.95,
    },
    Segment {
        id: "eu",
        title: "EU airspace alert",
        source_start: 9.95,
        source_end: 21.60,
    },
    Segment {
        id: "ai",
        title: "AI safety warnings",
        source_start: 21.60,
        source_end: 36.45,
    },
    Segment {
        id: "baby",
        title: "Baby killer inquiry",
        source_start: 36.45,
        source_end: 49.65,
    },
    Segment {
        id: "prince",
        title: "Prince security review",
        source_start: 49.65,
        source_end: 59.45,
    },
    Segment {
        id: "uk",
        title: "UK employment",
        source_start: 59.45,
        source_end: 72.45,
    },
    Segment {
        id: "emmy",
        title: "Emmy Awards 2026",
        source_start: 72.45,
        source_end: 83.00,
    },
];

/// A wipe between two stories.
pub struct Boundary {
    /// The headline that rides in with this wipe (the next story's).
    pub title: &'static str,
    /// Recording second the red band's edge enters at the bottom.
    pub red_enter: f64,
    /// Recording second the headline settles as the lower third.
    pub settle: f64,
}

pub const BOUNDARIES: [Boundary; 6] = [
    Boundary {
        title: "EU airspace alert",
        red_enter: 10.00,
        settle: 10.85,
    },
    Boundary {
        title: "AI safety warnings",
        red_enter: 21.65,
        settle: 23.15,
    },
    Boundary {
        title: "Baby killer inquiry",
        red_enter: 36.50,
        settle: 37.70,
    },
    Boundary {
        title: "Prince security review",
        red_enter: 49.70,
        settle: 50.90,
    },
    Boundary {
        title: "UK employment",
        red_enter: 59.50,
        settle: 61.05,
    },
    Boundary {
        title: "Emmy Awards 2026",
        red_enter: 72.50,
        settle: 73.50,
    },
];

// The wipe's choreography, as fractions of the boundary's own length. The
// values come from the recording's frames: the red band covers the screen
// about 45 % into the wipe and leaves through the top near its end; the
// white band enters a third of the way in, rides at the screen's bottom
// edge until about halfway, then leaves with the reveal accelerating under
// it. All offsets are `Transform::y` values (positive up).

/// Red band keyframes: (recording second, `Transform::y`, curve).
pub fn red_keys(b: &Boundary) -> Vec<(f64, f64, &'static str)> {
    let d = b.settle - b.red_enter;
    vec![
        (b.red_enter - 0.02, -1.0, "Linear"),
        (b.red_enter + 0.45 * d, 0.0, "Linear"),
        (b.red_enter + 0.90 * d, 1.0, "Linear"),
    ]
}

/// White band keyframes, same shape.
pub fn white_keys(b: &Boundary) -> Vec<(f64, f64, &'static str)> {
    let d = b.settle - b.red_enter;
    vec![
        (b.red_enter + 0.33 * d, -1.0, "Linear"),
        (b.red_enter + 0.45 * d, -0.55, "Linear"),
        (b.red_enter + 0.70 * d, 0.25, "Linear"),
        (b.red_enter + 0.90 * d, 0.45, "Linear"),
        (b.red_enter + 1.10 * d, 1.0, "Linear"),
    ]
}

/// The red band event's window.
pub fn red_window(b: &Boundary) -> (f64, f64) {
    let d = b.settle - b.red_enter;
    (b.red_enter - 0.02, b.red_enter + 0.90 * d)
}

/// The white band event's window.
pub fn white_window(b: &Boundary) -> (f64, f64) {
    let d = b.settle - b.red_enter;
    (b.red_enter + 0.33 * d, b.red_enter + 1.10 * d)
}

/// How high above its resting place the headline rides in (a quarter of the
/// frame, measured from the recording).
pub const RIDING_RISE: f64 = 0.24;

/// The riding headline's window: it appears with the bands and hands over
/// to the static lower third as it settles.
pub fn riding_window(b: &Boundary) -> (f64, f64) {
    (b.red_enter + 0.25, b.settle - 0.05)
}

/// The static lower third's window: from the settle to 0.45 s into the next
/// wipe (the red band covers it there), the last one to the recording's end.
pub fn static_window(b: &Boundary, next_red_enter: Option<f64>) -> (f64, f64) {
    let end = next_red_enter.map_or(SOURCE_END, |r| r + 0.45);
    (b.settle - 0.05, end)
}

/// The riding headlines' track-motion keyframes, interleaved over all
/// boundaries: rise in at each wipe, settle, hold, rise again at the next.
pub fn riding_keys(boundaries: &[Boundary]) -> Vec<(f64, f64, &'static str)> {
    let mut keys = Vec::new();
    for b in boundaries {
        let (start, end) = riding_window(b);
        keys.push((start, RIDING_RISE, "Slow"));
        keys.push((end, 0.0, "Hold"));
    }
    keys
}

/// Recording seconds -> timeline ticks (i64).
pub fn ticks(source_seconds: f64) -> i64 {
    ((source_seconds - SOURCE_OFFSET).max(0.0) * TICKS_PER_SECOND as f64).round() as i64
}

/// Seconds -> tool-time seconds (the agent tools take timeline seconds).
pub fn timeline(source_seconds: f64) -> f64 {
    (source_seconds - SOURCE_OFFSET).max(0.0)
}

// The lower third's layout, in the frame's fractions and points (a point is
// a 200th of the frame's height, as `org.bananav.TitlesText` takes `size`).
// Measured from the recording: the headline's box top sits at 77.8 % of the
// frame's height, its left edge at 14.8 % of the width; the red NEWS chip
// sits above it, a touch further left.

pub const HEADLINE_LOCATION: [f64; 2] = [0.148, 0.222];
pub const HEADLINE_SIZE: f64 = 20.0;
pub const HEADLINE_FONT: &str = "Georgia";
pub const CHIP_LOCATION: [f64; 2] = [0.1406, 0.278];
pub const CHIP_SIZE: f64 = 6.5;
pub const CHIP_TEXT: &str = "B B C  NEWS";

/// The two band colors, video-range.
pub const RED: &str = "#b50b0c";
pub const WHITE: &str = "#eceeee";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_butt_joint_in_order() {
        for w in SEGMENTS.windows(2) {
            assert!((w[0].source_end - w[1].source_start).abs() < 1e-9);
        }
        assert!((SEGMENTS[0].source_start - SOURCE_OFFSET).abs() < 1e-9);
        assert!((SEGMENTS[6].source_end - SOURCE_END).abs() < 1e-9);
        for s in &SEGMENTS {
            assert!(s.source_end > s.source_start);
        }
    }

    #[test]
    fn boundaries_sit_inside_their_segments() {
        for b in &BOUNDARIES {
            let d = b.settle - b.red_enter;
            assert!(d > 0.4 && d < 2.0, "wipe length {} looks wrong", d);
            // The incoming story's clip must already run under the wipe.
            let incoming = SEGMENTS
                .iter()
                .find(|s| s.title == b.title)
                .expect("every boundary names a segment");
            assert!(incoming.source_start <= b.red_enter + 0.45 * d);
        }
    }

    #[test]
    fn band_keys_rise_and_stay_sorted() {
        for b in &BOUNDARIES {
            let r = red_keys(b);
            let w = white_keys(b);
            for keys in [&r, &w] {
                for k in keys.windows(2) {
                    assert!(k[1].0 > k[0].0, "keyframes must ascend");
                    assert!(k[1].1 > k[0].1, "bands only travel up");
                }
            }
            assert_eq!(r.first().unwrap().1, -1.0, "red starts below the screen");
            assert_eq!(w.last().unwrap().1, 1.0);
        }
    }

    #[test]
    fn windows_are_inside_the_clone() {
        for (i, b) in BOUNDARIES.iter().enumerate() {
            let next = BOUNDARIES.get(i + 1).map(|n| n.red_enter);
            let (rs, re) = red_window(b);
            let (ws, we) = white_window(b);
            let (ds, de) = riding_window(b);
            let (ss, se) = static_window(b, next);
            for (s, e) in [(rs, re), (ws, we), (ds, de), (ss, se)] {
                assert!(s < e && s >= SOURCE_OFFSET && e <= SOURCE_END + 1e-9);
            }
            assert!(rs < ws && de <= ss, "riding hands over to the static");
        }
    }

    #[test]
    fn riding_keys_alternate_rise_and_hold() {
        let keys = riding_keys(&BOUNDARIES);
        assert_eq!(keys.len(), 12);
        for k in keys.windows(2) {
            assert!(k[1].0 > k[0].0);
        }
        assert_eq!(keys[0].1, RIDING_RISE);
        assert_eq!(keys[1].1, 0.0);
        assert_eq!(keys[1].2, "Hold");
    }

    #[test]
    fn ticks_match_the_timeline() {
        assert_eq!(ticks(5.0), 0);
        assert_eq!(ticks(6.0), TICKS_PER_SECOND);
        assert_eq!(ticks(4.0), 0, "before the clone's start clamps to zero");
        assert_eq!(timeline(10.0), 5.0);
    }
}
