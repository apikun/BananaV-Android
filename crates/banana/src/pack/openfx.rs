//! The pack's OpenFX: the effects of the openfx-misc set, worked out in
//! BananaV's own ways from what they do — the color correct and the grade,
//! the exposure and the white balance, the log conversions, the shuffle,
//! the quantize, the keyers and the despill, the matte monitor, the crop,
//! the reformat, the mirror and the lens, the generators, the retime — and
//! the pattern tracker, whose points the host follows and whose finding is
//! laid on the picture as a stabilize, a match move or a corner pin.

use super::distort::{inverse, on_plane, square_to, times};
use crate::fx::{B, EDGES, Fx, Group, Handle};
use crate::generated::k;
use crate::graph::Slot;
use crate::nums;

/// What the tracker's Track button asks for: the points', their switches',
/// and the tracking's own settings, by name, in the order the host reads
/// them.
const TRACKING: &str = "points p1 p2 p3 p4 use1 use2 use3 use4 trackPattern trackSearch trackMetric trackRecenter trackPrecision trackDirection trackInterval";

fn fx(id: &'static str, name: &'static str, group: Group, about: &'static str) -> Fx {
    Fx::filter(id, name, group, about)
}

/// The last setting marked as one the host keeps and the card does not
/// show (an anchor, or a value only the tracking writes).
fn tucked(f: Fx) -> Fx {
    let mut f = f;
    if let Some(p) = f.params.last_mut() {
        p.still = true;
        p.hidden = true;
    }
    f
}

// The tracker.

/// The places a fit maps from or to: the points in order round their quad,
/// a small square, a strip or a parallelogram made for the ones missing.
fn quad_of(points: &[[f32; 2]]) -> [[f32; 2]; 4] {
    match points.len() {
        0 => [[0.0, 0.0]; 4],
        1 => {
            let c = points[0];
            let s = [0.04, 0.04];
            [
                [c[0] - s[0], c[1] - s[1]],
                [c[0] + s[0], c[1] - s[1]],
                [c[0] + s[0], c[1] + s[1]],
                [c[0] - s[0], c[1] + s[1]],
            ]
        }
        2 => {
            let (a, b) = (points[0], points[1]);
            let d = [-(b[1] - a[1]), b[0] - a[0]];
            let long = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-4);
            let d = [d[0] / long * 0.06, d[1] / long * 0.06];
            [a, b, [b[0] + d[0], b[1] + d[1]], [a[0] + d[0], a[1] + d[1]]]
        }
        3 => {
            let (a, b, c) = (points[0], points[1], points[2]);
            [a, b, c, [a[0] + b[0] - c[0], a[1] + b[1] - c[1]]]
        }
        _ => [points[0], points[1], points[2], points[3]],
    }
}

/// The rows taking `from`'s places to `to`'s (one to one, in order).
fn fit(from: &[[f32; 2]], to: &[[f32; 2]]) -> [f32; 9] {
    match inverse(square_to(quad_of(from))) {
        Some(inv) => times(square_to(quad_of(to)), inv),
        None => [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    }
}

pub fn tracker() -> Fx {
    fx(
        "Tracker",
        "Tracker",
        Group::Motion,
        "OpenFX's pattern tracker: points matched from frame to frame by the box of pixels about them, then laid on the picture as a stabilize, a match move or a corner pin. Press Track and the host follows the points, keyframing them.",
    )
    .point("p1", "Point 1", [0.4, 0.55])
    .point("p2", "Point 2", [0.6, 0.55])
    .point("p3", "Point 3", [0.4, 0.45])
    .point("p4", "Point 4", [0.6, 0.45])
    .toggle("use1", "Track Point 1", true)
    .toggle("use2", "Track Point 2", false)
    .toggle("use3", "Track Point 3", false)
    .toggle("use4", "Track Point 4", false)
    .section("tracker", "Tracking", true)
    .num("trackPattern", "Pattern Size", 2.0, 0.5, 10.0)
    .hint("The box of pixels matched about each point, as percents of the frame's height.")
    .num("trackSearch", "Search Size", 4.0, 1.0, 20.0)
    .hint("How far about each point it looks for the pattern, as percents of the frame's height.")
    .choice(
        "trackMetric",
        "Compare",
        2,
        &["Least Squares", "Least Difference", "Pattern Match"],
    )
    .hint("How a candidate box is judged: least squares, least difference, or how well the pattern correlates (the steadiest under light that changes).")
    .toggle("trackRecenter", "Refresh Pattern", false)
    .hint("The pattern is taken again from each frame it finds — it follows slowly changing things, but may drift.")
    .choice("trackPrecision", "Precision", 0, &["Balanced", "High Precision"])
    .choice("trackDirection", "Direction", 2, &["Forward", "Backward", "Both"])
    .int("trackInterval", "Keyframe Interval", 1, 1, 30)
    .button("track", "Track", TRACKING)
    .hint("Follows the points from the cursor on, keyframing them and setting their anchors.")
    .end()
    .section("apply", "Apply", true)
    .choice(
        "applyMode",
        "Apply",
        0,
        &["None", "Stabilize", "Match Move", "Corner Pin"],
    )
    .hint("Stabilize holds the tracked points still; a match move lays their motion on the picture; a corner pin maps the points' quad to where they are now.")
    .edges(0)
    .end()
}

pub fn tracker_draw(b: &mut B<'_>) -> Slot {
    if b.i("applyMode") == 0 {
        return b.src();
    }
    let mut from = Vec::new();
    let mut to = Vec::new();
    for n in 0..4 {
        let (point, anchor, use_it) = (
            format!("p{}", n + 1),
            format!("anchor{}", n + 1),
            format!("use{}", n + 1),
        );
        if b.on(&use_it) {
            to.push(b.p(&point));
            from.push(b.p(&anchor));
        }
    }
    if from.is_empty() {
        return b.src();
    }
    // The rows from the picture to the screen: back along the tracked
    // motion to hold it still, or along it to lay the motion on.
    let m = if b.i("applyMode") == 2 {
        fit(&from, &to)
    } else {
        fit(&to, &from)
    };
    on_plane(b, b.src(), m, 0.0, b.i("edges"))
}

// The color effects.

pub fn color_correct() -> Fx {
    let f = fx(
        "ColorCorrect",
        "Color Correct",
        Group::Color,
        "OpenFX's color correct: saturation, contrast, gamma, gain and offset for the whole picture, and again each for the shadows, the midtones and the highlights, weighed by where the light lies.",
    )
    .within("mSaturation", "Master Saturation", 1.0, 0.0, 4.0)
    .within("mContrast", "Master Contrast", 1.0, 0.0, 4.0)
    .within("mGamma", "Master Gamma", 1.0, 0.2, 5.0)
    .num("mGain", "Master Gain", 1.0, 0.0, 4.0)
    .num("mOffset", "Master Offset", 0.0, -1.0, 1.0)
    .within("sSaturation", "Shadows Saturation", 1.0, 0.0, 4.0)
    .within("sContrast", "Shadows Contrast", 1.0, 0.0, 4.0)
    .within("sGamma", "Shadows Gamma", 1.0, 0.2, 5.0)
    .num("sGain", "Shadows Gain", 1.0, 0.0, 4.0)
    .num("sOffset", "Shadows Offset", 0.0, -1.0, 1.0)
    .within("midSaturation", "Midtones Saturation", 1.0, 0.0, 4.0)
    .within("midContrast", "Midtones Contrast", 1.0, 0.0, 4.0)
    .within("midGamma", "Midtones Gamma", 1.0, 0.2, 5.0)
    .num("midGain", "Midtones Gain", 1.0, 0.0, 4.0)
    .num("midOffset", "Midtones Offset", 0.0, -1.0, 1.0)
    .within("hSaturation", "Highlights Saturation", 1.0, 0.0, 4.0)
    .within("hContrast", "Highlights Contrast", 1.0, 0.0, 4.0)
    .within("hGamma", "Highlights Gamma", 1.0, 0.2, 5.0)
    .num("hGain", "Highlights Gain", 1.0, 0.0, 4.0)
    .num("hOffset", "Highlights Offset", 0.0, -1.0, 1.0);
    f.section("ranges", "Ranges", false)
        .within("shadowRange", "Shadows To", 9.0, 1.0, 50.0)
        .hint("The light below which the shadows' work fades out, as percents.")
        .within("highlightRange", "Highlights From", 50.0, 1.0, 99.0)
        .hint("The light over which the highlights' work fades in, as percents.")
        .end()
        .toggle("ccTest", "Show Ranges", false)
        .hint("Draws the three ranges instead of the picture.")
        .preset(
            "Warm",
            &[
                ("midContrast", &[1.1]),
                ("midGamma", &[0.92]),
                ("sOffset", &[0.02]),
            ],
        )
        .preset(
            "Print Look",
            &[
                ("mContrast", &[1.15]),
                ("mSaturation", &[1.15]),
                ("hGain", &[0.96]),
            ],
        )
        .preset(
            "Night for Day",
            &[
                ("sSaturation", &[0.4]),
                ("sGamma", &[1.3]),
                ("midGain", &[0.85]),
                ("hSaturation", &[0.6]),
            ],
        )
        .draw(|b| {
            let five = |b: &B<'_>, pre: &str| -> [f32; 5] {
                [
                    b.n(&format!("{pre}Saturation")),
                    b.n(&format!("{pre}Contrast")),
                    1.0 / b.f64(&format!("{pre}Gamma")).max(0.05) as f32,
                    b.n(&format!("{pre}Gain")),
                    b.n(&format!("{pre}Offset")),
                ]
            };
            let n = nums![
                five(b, "m"),
                five(b, "s"),
                five(b, "mid"),
                five(b, "h"),
                [b.k("shadowRange"), b.k("highlightRange"), 0.0, 0.0],
            ];
            b.run(k::CCORRECT, &[b.src()], n, [b.i("ccTest"), 0, 0, 0])
        })
}

pub fn grade() -> Fx {
    fx(
        "Grade",
        "Grade",
        Group::Color,
        "OpenFX's grade: the picture's black and white points carried to a lift and a gain, then multiplied, shifted and powered, the same seven for all channels, the way taken back to undo it.",
    )
    .num("blackPoint", "Black Point", 0.0, -1.0, 1.0)
    .num("whitePoint", "White Point", 1.0, 0.0, 4.0)
    .num("lift", "Lift", 0.0, -1.0, 1.0)
    .num("gain", "Gain", 1.0, 0.0, 4.0)
    .num("multiply", "Multiply", 1.0, 0.0, 4.0)
    .num("offset", "Offset", 0.0, -1.0, 1.0)
    .within("gamma", "Gamma", 1.0, 0.2, 5.0)
    .toggle("reverse", "Reverse", false)
    .hint("Takes the grade back off the picture.")
    .toggle("clampBlack", "Clamp Black", true)
    .toggle("clampWhite", "Clamp White", false)
    .preset("Lifted Night", &[("lift", &[0.06]), ("gain", &[0.92])])
    .preset("Pulled Key", &[("blackPoint", &[0.08]), ("whitePoint", &[0.9])])
    .preset("Bleached", &[("multiply", &[1.3]), ("gamma", &[0.85])])
    .draw(|b| {
        let (bp, wp) = (b.n("blackPoint"), b.n("whitePoint"));
        let (lift, gain) = (b.n("lift"), b.n("gain"));
        let d = wp - bp;
        let slope = if d.abs() < 1e-4 {
            0.0
        } else {
            b.n("multiply") * (gain - lift) / d
        };
        let shift = b.n("offset") + lift - slope * bp;
        let n = nums![slope, shift, (1.0 / b.f64("gamma").max(0.05)) as f32];
        b.run(
            k::GRADE,
            &[b.src()],
            n,
            [b.i("reverse"), b.i("clampBlack"), b.i("clampWhite"), 0],
        )
    })
}

pub fn exposure() -> Fx {
    fx(
        "Exposure",
        "Exposure",
        Group::Color,
        "OpenFX's exposure: the picture made brighter or darker in stops, as a camera's would be, with the dark a little under it.",
    )
    .num("stops", "Stops", 0.0, -10.0, 10.0)
    .num("blackPoint", "Black Point", 0.0, 0.0, 0.5)
    .preset("Two Stops Over", &[("stops", &[2.0])])
    .preset("One Stop Under", &[("stops", &[-1.0])])
    .draw(|b| {
        let m = (b.f64("stops")).exp2() as f32;
        let bp = b.n("blackPoint").clamp(0.0, 0.99);
        let shift = (m - 1.0) * bp / (1.0 - bp);
        // The matrix kernel's rows: a diagonal that scales, a shift under
        // each, its own four at their neutral.
        let n = nums![
            m, 0.0, 0.0, shift, 0.0, m, 0.0, shift, 0.0, 0.0, m, shift, 1.0, 1.0, 1.0, 1.0,
        ];
        b.run(k::MATRIX, &[b.src()], n, [0, 0, 0, 0])
    })
}

/// A white's place: its x and y on the chromaticity diagram, from the
/// temperature along the Planckian or the daylight locus, pushed aside by
/// the tint (how far off the locus).
fn white_xy(temp: f64, tint: f64, locus: usize) -> [f64; 2] {
    let t = temp.clamp(1_667.0, 25_000.0);
    let (mut x, mut y) = if locus == 1 || (locus == 0 && t < 4_000.0) {
        // The Planckian locus, by its rational fits (Krystek's).
        let u = (0.860_117_757 + 1.541_182_54e-4 * t + 1.286_412_12e-7 * t * t)
            / (1.0 + 8.424_202_35e-4 * t + 7.081_451_63e-7 * t * t);
        let v = (0.317_398_726 + 4.228_062_45e-5 * t + 4.204_816_91e-8 * t * t)
            / (1.0 - 2.897_418_16e-5 * t + 1.614_560_53e-7 * t * t);
        // From the (u, v) of 1960 back to (x, y) of 1931.
        let den = 2.0 * u - 8.0 * v + 4.0;
        (3.0 * u / den, 2.0 * v / den)
    } else {
        let x = if t <= 7_000.0 {
            -4.607_0e9 / (t * t * t) + 2.967_8e6 / (t * t) + 0.099_11e3 / t + 0.244_063
        } else {
            -2.006_4e9 / (t * t * t) + 1.901_8e6 / (t * t) + 0.247_48e3 / t + 0.237_040
        };
        let y = -3.0 * x * x + 2.87 * x - 0.275;
        (x, y)
    };
    // The tint: off the locus, along its normal, in the (u, v) of 1960.
    if tint != 0.0 {
        let to_uv = |x: f64, y: f64| {
            let den = 6.0 * x - 16.0 * y + 12.0;
            [4.0 * x / den, 9.0 * y / den]
        };
        let at = to_uv(x, y);
        let e = 1e-4;
        let near = to_uv(x + e, y);
        let h = (near[1] - at[1]) / e; // dy/dx of the locus there
        let long = (1.0 + h * h).sqrt();
        let (nx, ny) = (-h / long, 1.0 / long); // the normal, toward +v
        let uv = [at[0] + nx * tint, at[1] + ny * tint];
        let den = 2.0 * uv[0] - 8.0 * uv[1] + 4.0;
        x = 3.0 * uv[0] / den;
        y = 2.0 * uv[1] / den;
    }
    [x.max(1e-6), y.max(1e-6)]
}

/// The rows taking a color of Rec. 709 lit by `from` to the same color lit
/// by D65: a Bradford adaptation from one white to the other.
fn white_balance_matrix(from: [f64; 2]) -> [f32; 9] {
    let xyz_of = |p: [f64; 2]| [p[0] / p[1], 1.0, (1.0 - p[0] - p[1]) / p[1]];
    let white = [0.312_7, 0.329_0];
    let d65 = xyz_of(white);
    // Rec. 709's primaries' XYZ, each scaled so the three together make
    // the white.
    let chroma = [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06]];
    let mut cols = [[0.0; 3]; 3];
    for (n, c) in chroma.iter().enumerate() {
        cols[n].copy_from_slice(&xyz_of(*c));
    }
    // The scales: columns × scales = the white's XYZ, by Cramer's rule.
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let mut m = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            m[r][c] = cols[c][r];
        }
    }
    let base = det(&m);
    let mut scales = [1.0; 3];
    if base.abs() > 1e-9 {
        for c in 0..3 {
            let mut sub = m;
            for r in 0..3 {
                sub[r][c] = d65[r];
            }
            scales[c] = det(&sub) / base;
        }
    }
    // To XYZ with the scales in, Bradford's adaptation from the source
    // white to D65, and back.
    let mut to_xyz = [[0.0; 3]; 3];
    for c in 0..3 {
        for r in 0..3 {
            to_xyz[r][c] = cols[c][r] * scales[c];
        }
    }
    let cat = [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ];
    let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
        std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
    };
    let inverse3 = |m: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
        let d = det(&m);
        if d.abs() < 1e-12 {
            return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        }
        std::array::from_fn(|r| {
            std::array::from_fn(|c| {
                let a = m[(r + 1) % 3][(c + 1) % 3];
                let b = m[(r + 1) % 3][(c + 2) % 3];
                let e = m[(r + 2) % 3][(c + 1) % 3];
                let f = m[(r + 2) % 3][(c + 2) % 3];
                (a * f - b * e) / d
            })
        })
    };
    let source = xyz_of(from);
    let cone = |m: [[f64; 3]; 3], v: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|r| (0..3).map(|k| m[r][k] * v[k]).sum())
    };
    let from_cone = cone(cat, source);
    let to_cone = cone(cat, d65);
    let diag = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            if r == c {
                to_cone[r] / from_cone[r].max(1e-9)
            } else {
                0.0
            }
        })
    });
    let full = mul(inverse3(cat), mul(diag, cat));
    let rows = mul(full, to_xyz);
    std::array::from_fn(|n| {
        let (r, c) = (n / 3, n % 3);
        rows[r][c] as f32
    })
}

pub fn white_balance() -> Fx {
    fx(
        "WhiteBalance",
        "White Balance",
        Group::Color,
        "OpenFX's white balance: the picture taken as lit by a white of a temperature and a tint, and moved to lit by the same white as the video's own, Bradford's adaptation doing the moving.",
    )
    .num("temperature", "Temperature", 6504.0, 1000.0, 25000.0)
    .hint("Kelvins of the light the picture was shot in. 6504 is the video's own white.")
    .num("tint", "Tint", 0.0, -0.1, 0.1)
    .hint("How far off the locus of whites, green to magenta.")
    .choice("locus", "Locus", 0, &["Auto", "Tungsten", "Daylight"])
    .hint("Which line of whites the temperature is read along: auto picks, tungsten is the hot body's, daylight is the sky's.")
    .preset("Tungsten Fix", &[("temperature", &[3_200.0])])
    .preset("Cloudy Fix", &[("temperature", &[7_000.0])])
    .preset("Fluorescent", &[("temperature", &[4_200.0]), ("tint", &[0.02])])
    .draw(|b| {
        let t = b.f64("temperature");
        let tint = b.f64("tint");
        let locus = b.i("locus").clamp(0, 2) as usize;
        let white = white_xy(t, tint, locus);
        let m = white_balance_matrix(white);
        // Neutral when the white is the video's own: near D65, pass through.
        let near = (white[0] - 0.3127).hypot(white[1] - 0.3290) < 2e-4;
        if near && tint == 0.0 {
            return b.src();
        }
        let n = nums![
            m[0], m[1], m[2], 0.0, m[3], m[4], m[5], 0.0, m[6], m[7], m[8], 0.0, 1.0, 1.0, 1.0,
            1.0,
        ];
        b.run(k::MATRIX, &[b.src()], n, [0, 0, 0, 0])
    })
}

pub fn shuffle() -> Fx {
    let channels: &[&str] = &["Red", "Green", "Blue", "Alpha", "Nothing", "All"];
    fx(
        "Shuffle",
        "Shuffle",
        Group::Stylize,
        "OpenFX's shuffle: each channel of the output taken from any channel of the picture — red, green, blue or the alpha — or from nothing, or from all of it.",
    )
    .choice("red", "Red From", 0, channels)
    .choice("green", "Green From", 1, channels)
    .choice("blue", "Blue From", 2, channels)
    .choice("alpha", "Alpha From", 3, channels)
    .preset("Alpha to Gray", &[("red", &[3.0]), ("green", &[3.0]), ("blue", &[3.0])])
    .preset("Swap Red and Blue", &[("red", &[2.0]), ("blue", &[0.0])])
    .preset("Luminance Split", &[("green", &[0.0]), ("blue", &[0.0])])
    .draw(|b| {
        let pick = |name: &str| b.i(name).clamp(0, 5);
        let packed = pick("red") | pick("green") << 3 | pick("blue") << 6 | pick("alpha") << 9;
        b.run(k::SHUFFLE, &[b.src()], nums![], [packed, 0, 0, 0])
    })
}

pub fn quantize() -> Fx {
    fx(
        "QuantizeOfx",
        "Quantize (OpenFX)",
        Group::Color,
        "OpenFX's quantize: the colors stepped to so many levels each way, with a checker's or a scatter's bit of noise so the steps do not band.",
    )
    .int("levels", "Levels", 8, 2, 64)
    .choice("dither", "Dither", 0, &["None", "Checker", "Scatter"])
    .seed()
    .preset("Retro", &[("levels", &[4.0]), ("dither", &[1.0])])
    .preset("Paper", &[("levels", &[6.0]), ("dither", &[2.0])])
    .draw(|b| {
        b.run(
            k::QUANTIZE,
            &[b.src()],
            nums![],
            [b.i("levels"), b.i("dither"), 0, 0],
        )
    })
}

pub fn log2lin() -> Fx {
    fx(
        "Log2Lin",
        "Log2Lin",
        Group::Color,
        "OpenFX's log to linear: scanned film's log colors and linear ones converted either way, by the black and the white on the scale and the film's gamma.",
    )
    .choice("operation", "Operation", 0, &["Log to Linear", "Linear to Log"])
    .num("black", "Black", 95.0, 0.0, 200.0)
    .num("white", "White", 685.0, 100.0, 1023.0)
    .within("gamma", "Film Gamma", 0.6, 0.001, 1.0)
    .preset("Cineon", &[])
    .preset("Full Range", &[("black", &[0.0]), ("white", &[1023.0])])
    .draw(|b| {
        let (black, white, gamma) = (b.n("black"), b.n("white"), b.n("gamma"));
        b.run(
            k::LOGCONV,
            &[b.src()],
            nums![black, black, black, white, white, white, gamma, gamma, gamma],
            [b.i("operation"), 0, 0, 0],
        )
    })
}

pub fn ploglin() -> Fx {
    fx(
        "PLogLin",
        "PLogLin",
        Group::Color,
        "OpenFX's printing log: one gray reference carrying linear colors into log ones and back, as scanned negatives are counted.",
    )
    .choice("operation", "Operation", 0, &["Log to Linear", "Linear to Log"])
    .within("linRef", "Linear Reference", 0.18, 0.001, 1.0)
    .num("logRef", "Log Reference", 445.0, 0.0, 1023.0)
    .within("nGamma", "Negative Gamma", 0.6, 0.001, 1.0)
    .within("density", "Density", 0.002, 0.0005, 0.01)
    .preset("Printing Density", &[])
    .draw(|b| {
        let n = nums![
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, b.n("linRef"), b.n("logRef"),
            b.n("nGamma"), b.n("density"),
        ];
        b.run(k::LOGCONV, &[b.src()], n, [2 + b.i("operation"), 0, 0, 0])
    })
}

// The keying effects.

pub fn chroma_keyer() -> Fx {
    fx(
        "ChromaKeyer",
        "Chroma Keyer",
        Group::Keying,
        "OpenFX's chroma keyer: a key color's own axis in Y'PbPr, what lies near it keyed out by the acceptance angle and the screen's color taken back off what stays, by the suppression angle.",
    )
    .color("key", "Key Color", [0.0, 1.0, 0.0])
    .choice("space", "Y'CbCr", 1, &["CCIR 601", "Rec. 709", "Rec. 2020"])
    .within("accept", "Acceptance Angle", 120.0, 10.0, 180.0)
    .within("suppress", "Suppression Angle", 40.0, 5.0, 90.0)
    .within("lift", "Lift", 0.0, 0.0, 1.0)
    .num("gain", "Gain", 1.0, 0.0, 2.0)
    .choice("show", "Output", 0, &["Keyed", "Matte", "Picture & Matte"])
    .preset("Green Screen", &[("key", &[0.0, 1.0, 0.0])])
    .preset("Blue Screen", &[("key", &[0.05, 0.2, 1.0])])
    .preset("Tight", &[("accept", &[70.0]), ("suppress", &[25.0])])
    .draw(|b| {
        let n = nums![
            b.color("key"),
            b.n("accept"),
            b.n("suppress"),
            b.n("lift"),
            b.n("gain"),
        ];
        b.run(
            k::CHROMAKEY,
            &[b.src()],
            n,
            [b.i("space"), b.i("show"), 0, 0],
        )
    })
}

pub fn despill() -> Fx {
    fx(
        "Despill",
        "Despill",
        Group::Keying,
        "OpenFX's despill: how far the screen's color stands over a mix of the other two taken back off the picture, some of red and blue brought in its place, or the amount shown as the matte.",
    )
    .choice("screen", "Screen", 0, &["Green", "Blue"])
    .within("spillMix", "Spillmap Mix", 50.0, 0.0, 100.0)
    .within("expand", "Expand", 0.0, 0.0, 100.0)
    .num("red", "Red", 0.0, -2.0, 2.0)
    .num("green", "Green", -1.0, -2.0, 2.0)
    .num("blue", "Blue", 0.0, -2.0, 2.0)
    .num("brightness", "Brightness", 0.0, -1.0, 1.0)
    .toggle("map", "Spillmap to Alpha", false)
    .preset("Green Screen", &[("screen", &[0.0])])
    .preset("Blue Screen", &[("screen", &[1.0]), ("green", &[0.0]), ("blue", &[-1.0])])
    .draw(|b| {
        let n = nums![
            b.k("spillMix"),
            b.k("expand"),
            b.n("red"),
            b.n("green"),
            b.n("blue"),
            b.n("brightness"),
        ];
        b.run(k::DESPILL, &[b.src()], n, [b.i("screen"), b.i("map"), 1, 0])
    })
}

pub fn keyer() -> Fx {
    fx(
        "Keyer",
        "Keyer",
        Group::Keying,
        "OpenFX's keyer: one thing taken of each pixel — its light, its color against the key's, its distance from the key's ray, its saturation, its least or its greatest, or a channel over the others — what lies near the center keyed out, softness easing the edge.",
    )
    .choice(
        "mode",
        "Key On",
        0,
        &[
            "Light",
            "Color",
            "Screen",
            "Saturation",
            "Least",
            "Greatest",
            "Red Screen",
            "Green Screen",
            "Blue Screen",
        ],
    )
    .color("key", "Key Color", [0.1, 0.9, 0.2])
    .within("center", "Center", 1.0, 0.0, 1.0)
    .hint("The taken value keyed out at, with the tolerance about it.")
    .within("tolerance", "Tolerance", 0.05, 0.0, 1.0)
    .within("softness", "Softness", 0.15, 0.0, 1.0)
    .toggle("invert", "Invert", false)
    .num("despill", "Despill", 1.0, 0.0, 2.0)
    .hint("How much of the key color is taken back off what stays (the screen and the color ways); nothing leaves it be.")
    .within("despillAngle", "Despill Angle", 120.0, 10.0, 180.0)
    .preset("Luma Key", &[("mode", &[0.0]), ("center", &[0.25])])
    .preset(
        "Green Screen Key",
        &[
            ("mode", &[7.0]),
            ("key", &[0.1, 0.9, 0.2]),
            ("tolerance", &[0.1]),
            ("softness", &[0.2]),
        ],
    )
    .draw(|b| {
        let n = nums![
            b.color("key"),
            b.n("center"),
            b.n("tolerance"),
            b.n("softness"),
            b.n("despill"),
            b.n("despillAngle"),
        ];
        b.run(k::KEYER, &[b.src()], n, [b.i("mode"), b.i("invert"), 0, 0])
    })
}

pub fn color_suppress() -> Fx {
    fx(
        "ColorSuppress",
        "Color Suppress",
        Group::Keying,
        "OpenFX's color suppress: one of the six colors taken out of the picture by how much of it stands over the others, its amount kept for the matte, so a despill or a color's own mask is made of it.",
    )
    .within("red", "Red", 0.0, 0.0, 1.0)
    .within("green", "Green", 1.0, 0.0, 1.0)
    .within("blue", "Blue", 0.0, 0.0, 1.0)
    .within("cyan", "Cyan", 0.0, 0.0, 1.0)
    .within("magenta", "Magenta", 0.0, 0.0, 1.0)
    .within("yellow", "Yellow", 0.0, 0.0, 1.0)
    .toggle("keepLuma", "Keep the Light", false)
    .hint("What the taking moves is put back, so only the color leaves.")
    .choice("show", "Output", 0, &["Picture", "Matte", "Picture & Matte"])
    .preset("Despill Green", &[("green", &[1.0])])
    .preset("Magenta Mask", &[("green", &[0.0]), ("magenta", &[1.0]), ("show", &[1.0])])
    .draw(|b| {
        let n = nums![
            b.n("red"),
            b.n("green"),
            b.n("blue"),
            b.n("cyan"),
            b.n("magenta"),
            b.n("yellow"),
        ];
        b.run(
            k::SUPPRESS,
            &[b.src()],
            n,
            [b.i("keepLuma"), b.i("show"), 0, 0],
        )
    })
}

pub fn matte_monitor() -> Fx {
    fx(
        "MatteMonitor",
        "Matte Monitor",
        Group::Keying,
        "OpenFX's matte monitor: what is partly see-through pushed toward half so the eye can read it, the picture's colors left as they are — a keyer's matte looked at closely.",
    )
    .within("slope", "Pull", 50.0, 0.0, 100.0)
    .preset("Full Pull", &[("slope", &[100.0])])
    .preset("A Hint", &[("slope", &[20.0])])
    .draw(|b| b.run(k::MATTE, &[b.src()], nums![b.k("slope")], [0, 0, 0, 0]))
}

// The geometry effects.

pub fn crop() -> Fx {
    fx(
        "Crop",
        "Crop",
        Group::Distort,
        "OpenFX's crop: what a rectangle does not cover taken away, its edges soft if asked, or the rectangle pulled to the whole frame.",
    )
    .toggle("enable", "Crop", true)
    .point("center", "Center", [0.5, 0.5])
    .handle(Handle::Point("center"))
    .within("width", "Width", 100.0, 1.0, 200.0)
    .hint("Percents of the frame's width.")
    .within("height", "Height", 100.0, 1.0, 200.0)
    .hint("Percents of the frame's height.")
    .num("softness", "Softness", 0.0, 0.0, 25.0)
    .hint("How far the edges fade, as percents of the frame's height.")
    .choice("mode", "Mode", 0, &["Cover the Rest", "Pull to Frame"])
    .choice("outside", "Outside", 1, &["Nothing", "Black"])
    .preset("Half Frame", &[("width", &[50.0]), ("height", &[50.0])])
    .preset("Reframe", &[("mode", &[1.0]), ("width", &[60.0]), ("height", &[80.0])])
    .draw(|b| {
        if !b.on("enable") {
            return b.src();
        }
        let shape = b.at.shape as f64;
        let half = [
            (b.f64("width") / 200.0 * shape) as f32,
            (b.f64("height") / 200.0) as f32,
        ];
        let n = nums![b.p("center"), half, b.k("softness")];
        b.run(
            k::CROP,
            &[b.src()],
            n,
            [b.i("mode"), b.i("outside"), 0, 0],
        )
    })
}

pub fn reformat() -> Fx {
    fx(
        "Reformat",
        "Reformat",
        Group::Distort,
        "OpenFX's reformat: the picture drawn into another shape's frame — fitted whole with bars at the sides, filling it with what does not fit cut, or stretched to it.",
    )
    .choice("fit", "Fit", 0, &["Letterbox", "Fill", "Stretch"])
    .choice(
        "shape",
        "Shape",
        0,
        &["16:9", "9:16", "1:1", "4:3", "2.39:1", "Custom"],
    )
    .num("custom", "Custom Ratio", 1.7777, 0.2, 4.0)
    .choice("outside", "Past the Edges", 0, EDGES)
    .preset("Vertical", &[("shape", &[1.0])])
    .preset("Square", &[("shape", &[2.0])])
    .preset("Cinema Fill", &[("fit", &[1.0]), ("shape", &[4.0])])
    .draw(|b| {
        let target = match b.i("shape") {
            1 => 0.5625,
            2 => 1.0,
            3 => 4.0 / 3.0,
            4 => 2.39,
            5 => b.f64("custom").max(0.2),
            _ => 16.0 / 9.0,
        };
        let own = f64::from(b.at.shape);
        // How much of the frame the picture is drawn over, each way: the
        // whole of it for a stretch, the most that keeps its shape for a
        // letterbox, the least that covers for a fill.
        let (dw, dh) = match b.i("fit") {
            1 => {
                if own > target {
                    (own / target, 1.0)
                } else {
                    (1.0, target / own)
                }
            }
            0 => {
                if own > target {
                    (1.0, target / own)
                } else {
                    (own / target, 1.0)
                }
            }
            _ => (1.0, 1.0),
        };
        let n = nums![dw as f32, dh as f32];
        b.run(k::REFIT, &[b.src()], n, [b.i("outside"), 0, 0, 0])
    })
}

pub fn mirror() -> Fx {
    fx(
        "Mirror",
        "Mirror",
        Group::Distort,
        "OpenFX's mirror: the picture thrown back about a place, up and down or side to side.",
    )
    .toggle("flip", "Vertical", false)
    .hint("Thrown back top to bottom.")
    .toggle("flop", "Horizontal", false)
    .hint("Thrown back side to side.")
    .point("center", "About", [0.5, 0.5])
    .handle(Handle::Point("center"))
    .edges(0)
    .preset("Reflection", &[("flop", &[1.0])])
    .preset("Water Line", &[("flip", &[1.0])])
    .draw(|b| {
        if !b.on("flip") && !b.on("flop") {
            return b.src();
        }
        let c = b.p("center");
        let flop = [-1.0f32, 0.0, 2.0 * c[0], 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let flip = [1.0f32, 0.0, 0.0, 0.0, -1.0, 2.0 * c[1], 0.0, 0.0, 1.0];
        let m = if b.on("flip") && b.on("flop") {
            times(flip, flop)
        } else if b.on("flop") {
            flop
        } else {
            flip
        };
        on_plane(b, b.src(), m, 0.0, b.i("edges"))
    })
}

pub fn lens_distortion() -> Fx {
    fx(
        "LensDistort",
        "Lens Distortion",
        Group::Distort,
        "OpenFX's lens distortion: the picture bent as a wide lens bends it, or straightened back, by the barrel and the second term about the lens's middle.",
    )
    .choice("direction", "Way", 0, &["Bend", "Straighten"])
    .num("k1", "Barrel", 0.0, -0.5, 0.5)
    .num("k2", "Second Term", 0.0, -0.25, 0.25)
    .within("squeeze", "Squeeze Across", 100.0, 50.0, 200.0)
    .hint("How much the bend is held off across the frame (an anamorphic lens's squeeze).")
    .num("zoom", "Zoom", 100.0, 60.0, 200.0)
    .hint("How much the frame is drawn in to keep its edges.")
    .point("center", "Center", [0.5, 0.5])
    .handle(Handle::Point("center"))
    .edges(0)
    .preset("Wide Lens", &[("k1", &[0.2])])
    .preset("Fix a Wide Lens", &[("k1", &[0.2]), ("direction", &[1.0]), ("zoom", &[115.0])])
    .preset("Fisheye", &[("k1", &[0.35]), ("k2", &[0.1])])
    .draw(|b| {
        if b.n("k1") == 0.0 && b.n("k2") == 0.0 {
            return b.src();
        }
        let n = nums![
            b.p("center"),
            b.n("k1"),
            b.n("k2"),
            b.k("squeeze"),
            b.k("zoom"),
        ];
        b.run(k::LENS_D, &[b.src()], n, [b.i("direction"), b.i("edges"), 0, 0])
    })
}

// The generators.

pub fn constant() -> Fx {
    Fx::generator(
        "ConstantOfx",
        "Constant (OpenFX)",
        "OpenFX's constant: one color, whole and even, to lay under or over.",
    )
    .color("color", "Color", [0.15, 0.4, 0.75])
    .within("alpha", "Opacity", 100.0, 0.0, 100.0)
    .lay(0)
    .preset("Sky", &[("color", &[0.35, 0.55, 0.85])])
    .preset("Ink", &[("color", &[0.05, 0.05, 0.08])])
    .draw(|b| {
        b.run(
            k::FILL,
            &[b.src()],
            nums![b.color("color"), b.k("alpha")],
            [0, 0, 0, 0],
        )
    })
}

pub fn checkerboard() -> Fx {
    Fx::generator(
        "CheckerboardOfx",
        "Checkerboard (OpenFX)",
        "OpenFX's checkerboard: boxes of two colors alternating, a line at their edges if asked, and the frame's middle marked.",
    )
    .num("size", "Box Size", 5.0, 0.5, 25.0)
    .hint("A box's height, as percents of the frame's.")
    .num("aspect", "Width Over Height", 1.0, 0.25, 4.0)
    .choice("origin", "Boxes From", 0, &["The Middle", "The Corner"])
    .color("color0", "First Color", [0.1, 0.1, 0.1])
    .color("color1", "Second Color", [0.5, 0.5, 0.5])
    .color("color2", "Third Color", [0.1, 0.1, 0.1])
    .color("color3", "Fourth Color", [0.5, 0.5, 0.5])
    .section("lines", "Lines", false)
    .color("lineColor", "Line Color", [1.0, 1.0, 1.0])
    .num("lineWidth", "Line Width", 0.0, 0.0, 2.0)
    .hint("Percents of the frame's height.")
    .toggle("centerline", "Middle Mark", true)
    .color("centerlineColor", "Mark Color", [1.0, 1.0, 0.0])
    .num("centerlineWidth", "Mark Width", 0.5, 0.0, 2.0)
    .end()
    .lay(0)
    .preset("Chess", &[("size", &[6.0])])
    .preset("Film Test", &[("size", &[3.0]), ("lineWidth", &[0.2])])
    .draw(|b| {
        let size = b.k("size").max(0.004);
        let n = nums![
            [size * b.f64("aspect").max(0.05) as f32, size],
            0.0,
            0.0,
            b.color("color0"),
            b.color("color1"),
            b.color("color2"),
            b.color("color3"),
            b.color("lineColor"),
            b.k("lineWidth"),
            b.color("centerlineColor"),
            b.k("centerlineWidth"),
        ];
        b.run(
            k::CHECKER,
            &[b.src()],
            n,
            [b.i("origin"), i32::from(b.on("centerline")), 0, 0],
        )
    })
}

pub fn color_bars() -> Fx {
    Fx::generator(
        "ColorBarsOfx",
        "Color Bars (OpenFX)",
        "OpenFX's color bars: a test card's seven bars, the reversed strip under them and the darkest steps at the bottom, SMPTE's or EBU's, as bright as asked.",
    )
    .within("intensity", "Brightness", 75.0, 0.0, 100.0)
    .choice("card", "Card", 0, &["SMPTE", "EBU"])
    .lay(0)
    .preset("Full Bright", &[("intensity", &[100.0])])
    .preset("EBU Card", &[("card", &[1.0])])
    .draw(|b| {
        b.run(
            k::BARS,
            &[b.src()],
            nums![b.k("intensity")],
            [b.i("card"), 0, 0, 0],
        )
    })
}

// The time effects.

pub fn retime() -> Fx {
    fx(
        "Retime",
        "Retime",
        Group::Time,
        "OpenFX's retime: the picture played faster or slower, the frames between blended or the nearest taken, the way its speed is set saying how.",
    )
    .num("speed", "Speed", 1.0, 0.1, 10.0)
    .hint("How many times as fast; under one it is slower.")
    .choice("interp", "Between Frames", 0, &["Blend", "Nearest"])
    .preset("Half Speed", &[("speed", &[0.5])])
    .preset("Double Speed", &[("speed", &[2.0])])
    .preset("Slow Drift", &[("speed", &[0.25])])
    .frames(|v, f| {
        let s = v.f64("speed").max(0.01);
        let t = f / s;
        if v.i("interp") == 0 {
            let lo = t.floor();
            if t - lo > 1e-6 {
                return vec![lo, lo + 1.0];
            }
        } else {
            return vec![t.round()];
        }
        vec![t]
    })
    .draw(|b| {
        if b.at.others < 2 {
            return b.other(0);
        }
        let s = b.f64("speed").max(0.01) as f32;
        let t = (b.at.frame as f32) / s;
        let frac = t - t.floor();
        b.mix(b.other(0), b.other(1), frac)
    })
}

/// Every effect of this set, in the order they are listed.
pub fn list() -> Vec<Fx> {
    let mut tracker = tracker();
    let anchors = [
        ("anchor1", "Anchor 1", [0.4, 0.55]),
        ("anchor2", "Anchor 2", [0.6, 0.55]),
        ("anchor3", "Anchor 3", [0.4, 0.45]),
        ("anchor4", "Anchor 4", [0.6, 0.45]),
    ];
    for (name, label, at) in anchors {
        tracker = tucked(tracker.point(name, label, at));
    }
    tracker = tracker
        .draw(tracker_draw)
        .preset("Steady Shot", &[("applyMode", &[1.0]), ("use1", &[1.0])])
        .preset(
            "Follow the Motion",
            &[("applyMode", &[2.0]), ("use1", &[1.0])],
        )
        .preset(
            "Four Corners",
            &[
                ("applyMode", &[3.0]),
                ("use1", &[1.0]),
                ("use2", &[1.0]),
                ("use3", &[1.0]),
                ("use4", &[1.0]),
                ("p1", &[0.3, 0.7]),
                ("p2", &[0.7, 0.7]),
                ("p3", &[0.7, 0.3]),
                ("p4", &[0.3, 0.3]),
            ],
        )
        .handle(Handle::Point("p1"))
        .handle(Handle::Point("p2"))
        .handle(Handle::Point("p3"))
        .handle(Handle::Point("p4"));
    vec![
        tracker,
        color_correct(),
        grade(),
        exposure(),
        white_balance(),
        shuffle(),
        quantize(),
        log2lin(),
        ploglin(),
        chroma_keyer(),
        despill(),
        keyer(),
        color_suppress(),
        matte_monitor(),
        crop(),
        reformat(),
        mirror(),
        lens_distortion(),
        constant(),
        checkerboard(),
        color_bars(),
        retime(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fit maps the places it was given to where they went, and its rows
    /// taken back map the other way.
    #[test]
    fn a_fit_takes_the_places_to_where_they_went() {
        let from = vec![[0.2, 0.3], [0.6, 0.3], [0.6, 0.7]];
        let to = vec![[0.1, 0.2], [0.7, 0.25], [0.65, 0.8]];
        let m = fit(&from, &to);
        for (a, b) in from.iter().zip(&to) {
            let p = apply(m, *a);
            assert!(
                (p[0] - b[0]).abs() < 1e-4 && (p[1] - b[1]).abs() < 1e-4,
                "{p:?}"
            );
        }
    }

    /// One point's fit moves, two turn and grow, three lean, four lean in
    /// perspective: each maps the places given, a square's to a square's.
    #[test]
    fn a_square_maps_whatever_the_count_of_points() {
        let square = [[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]];
        let turned: Vec<[f32; 2]> = square
            .map(|p| {
                let (s, c) = 0.3f32.sin_cos();
                [
                    0.5 + (p[0] - 0.5) * c - (p[1] - 0.5) * s,
                    0.5 + (p[0] - 0.5) * s + (p[1] - 0.5) * c,
                ]
            })
            .to_vec();
        for n in 1..=4usize {
            let from: Vec<[f32; 2]> = square[..n].to_vec();
            let to: Vec<[f32; 2]> = turned[..n].to_vec();
            let m = fit(&from, &to);
            // One point's fit can only move, so only the point itself is
            // asked of it; the rest know the turn.
            let asked: Vec<(&[f32; 2], &[f32; 2])> = if n == 1 {
                vec![(&square[0], &turned[0])]
            } else {
                square.iter().zip(&turned).collect()
            };
            for (a, b) in asked {
                let p = apply(m, *a);
                assert!(
                    (p[0] - b[0]).abs() < 1e-3 && (p[1] - b[1]).abs() < 1e-3,
                    "{n}: {p:?}"
                );
            }
        }
    }

    /// Where the rows take a place.
    fn apply(m: [f32; 9], p: [f32; 2]) -> [f32; 2] {
        let w = m[6] * p[0] + m[7] * p[1] + m[8];
        let w = if w.abs() < 1e-9 { 1e-9 } else { w };
        [
            (m[0] * p[0] + m[1] * p[1] + m[2]) / w,
            (m[3] * p[0] + m[4] * p[1] + m[5]) / w,
        ]
    }
}
