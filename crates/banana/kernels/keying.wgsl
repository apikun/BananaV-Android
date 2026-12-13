// Banana Split's keying effects: a color pulled out of a picture, the
// green (or blue) of a screen taken back off it, a matte looked at.
// Each pixel where it is, its own color (straight) worked on and
// premultiplied again, unless the matte itself is what shows.

// The chroma keyer: the picture's color turned onto the key color's own
// axis in Y'PbPr, how near it lies deciding what is keyed out. f0-2: the
// key color, f3: the acceptance angle, f4: the suppression angle, f5: the
// lift, f6: the gain; i.x: the weights of Y' (0 CCIR 601, 1 Rec. 709,
// 2 Rec. 2020), i.y: what shows (0 the keyed picture, 1 the matte,
// 2 the picture with its new matte).
fn k_chromakey(p: vec2<i32>) -> vec4<f32> {
    let c = at0(p.x, p.y);
    let s = straight(c);
    let weights = vec3<f32>(0.299, 0.587, 0.114);
    if P.i.x == 2 {
        return ypbpr_key(s, vec3<f32>(0.2627, 0.678, 0.0593), c.w);
    }
    if P.i.x == 1 {
        return ypbpr_key(s, vec3<f32>(0.2126, 0.7152, 0.0722), c.w);
    }
    return ypbpr_key(s, weights, c.w);
}

// The keying itself, on a straight color with `w` the luma weights.
fn ypbpr_key(s: vec3<f32>, w: vec3<f32>, a: f32) -> vec4<f32> {
    let key = pf3(0u);
    let accept = pf(3u) * 0.01745329;
    let suppress = pf(4u) * 0.01745329;
    let lift = clamp(pf(5u), 0.0, 0.999);
    let gain = max(pf(6u), 1e-4);
    let k = ypbpr(key, w);
    let f = ypbpr(s, w);
    let norm = max(length(k.yz) * 2.0, 1e-6);
    let along = vec2<f32>(k.y * 2.0 / norm, k.z * 2.0 / norm);
    let cb = f.y * 2.0;
    let cr = f.z * 2.0;
    let x = along.x * cb + along.y * cr;
    let z = -along.y * cb + along.x * cr;
    let tan_a = max(tan(accept * 0.5), 1e-5);
    let tan_b = max(tan(suppress * 0.5), 1e-5);
    var kfg = 0.0;
    if x > 0.0 && abs(z) / x <= tan_a {
        kfg = x - abs(z) / tan_a;
    }
    kfg = clamp(kfg, 0.0, 1.0);
    // The screen's color is taken back off what stays.
    var rgb = s;
    if x - abs(z) / tan_b > 0.0 {
        rgb = vec3<f32>(max(f.x, 0.0));
    } else {
        let cb2 = clamp(cb - kfg * along.x * 0.5, -0.5, 0.5);
        let cr2 = clamp(cr - kfg * along.y * 0.5, -0.5, 0.5);
        rgb = from_ypbpr(vec3<f32>(f.x - k.x / norm * kfg, cb2, cr2), w);
    }
    var kbg = 0.0;
    if gain * norm <= 1e-4 || lift >= 0.999 {
        kbg = select(0.0, 1.0, kfg > 0.0);
    } else {
        kbg = clamp((kfg / (gain * norm) - lift) / (1.0 - lift), 0.0, 1.0);
    }
    let alpha = clamp(1.0 - kbg, 0.0, 1.0);
    if P.i.y == 1 {
        return back(vec3<f32>(alpha), 1.0);
    }
    if P.i.y == 2 {
        return back(s, alpha);
    }
    return back(max(rgb, vec3<f32>(0.0)), alpha);
}

// A color in Y'PbPr (its Y', its blue and its red differences).
fn ypbpr(c: vec3<f32>, w: vec3<f32>) -> vec3<f32> {
    let y = dot(c, w);
    let pb = 0.5 * (c.z - y) / max(1.0 - w.z, 1e-4);
    let pr = 0.5 * (c.x - y) / max(1.0 - w.x, 1e-4);
    return vec3<f32>(y, pb, pr);
}

// Y'PbPr back to a color.
fn from_ypbpr(v: vec3<f32>, w: vec3<f32>) -> vec3<f32> {
    let r = v.x + 2.0 * (1.0 - w.x) * v.z;
    let b = v.x + 2.0 * (1.0 - w.z) * v.y;
    let g = (v.x - w.x * r - w.z * b) / max(w.y, 1e-4);
    return vec3<f32>(r, g, b);
}

// The despill: how far the screen's color stands over a mix of the other
// two — the spill map — taken back off the picture, or shown as the matte.
// f0: the mix, f1: how far the map is widened, f2-4: how much of red,
// green and blue comes back, f5: the brightness put in the spill;
// i.x: which screen (0 green, 1 blue), i.y: what shows (0 the picture,
// 1 the map as the matte), i.z: black held at nothing.
fn k_despill(p: vec2<i32>) -> vec4<f32> {
    let c = at0(p.x, p.y);
    let s = straight(c);
    let mix = clamp(pf(0u), 0.0, 1.0);
    let wide = 1.0 - clamp(pf(1u), 0.0, 1.0);
    var spill = 0.0;
    if P.i.x == 1 {
        spill = max(s.z - (s.x * mix + s.y * (1.0 - mix)) * wide, 0.0);
    } else {
        spill = max(s.y - (s.x * mix + s.z * (1.0 - mix)) * wide, 0.0);
    }
    var o = s + vec3<f32>(spill * pf(2u), spill * pf(3u), spill * pf(4u)) + vec3<f32>(spill * pf(5u));
    if P.i.z == 1 {
        o = max(o, vec3<f32>(0.0));
    }
    if P.i.y == 1 {
        return back(s, clamp(spill, 0.0, 1.0));
    }
    return back(o, c.w);
}

// The keyer: a scalar taken of each pixel — its light, its color against
// the key's, its distance from the key's ray, its saturation, its least or
// its greatest — what lies near the center keyed out, the softness easing
// the edge. f0-2: the key color, f3: the center, f4: the tolerance about
// it, f5: the softness, f6: the despill, f7: the despill's angle;
// i.x: what is taken (0 the light, 1 the color, 2 the screen, 3 the
// saturation, 4 the least, 5 the greatest, 6-8 red, green, blue by the
// screen's rule), i.y: the matte turned over, i.z: the despill on.
fn k_keyer(p: vec2<i32>) -> vec4<f32> {
    let c = at0(p.x, p.y);
    let s = straight(c);
    let key = pf3(0u);
    let ksum = key.x + key.y + key.z;
    let kdir = key / max(length(key), 1e-6);
    var kfg = 0.0;
    if P.i.x == 1 {
        kfg = dot(s, key) / max(ksum, 1e-6);
    } else if P.i.x == 2 {
        let along = dot(s, kdir);
        let d = sqrt(max(dot(s, s) - along * along, 0.0));
        kfg = max(dot(s, key) / max(ksum, 1e-6) - d, 0.0);
    } else if P.i.x == 3 {
        let hi = max(max(s.x, s.y), s.z);
        kfg = (hi - min(min(s.x, s.y), s.z)) / max(hi, 1e-6);
    } else if P.i.x == 4 {
        kfg = min(min(s.x, s.y), s.z);
    } else if P.i.x == 5 {
        kfg = max(max(s.x, s.y), s.z);
    } else if P.i.x == 6 {
        kfg = clamp(1.0 - (s.x - max(s.y, s.z)), 0.0, 1.0);
    } else if P.i.x == 7 {
        kfg = clamp(1.0 - (s.y - max(s.x, s.z)), 0.0, 1.0);
    } else if P.i.x == 8 {
        kfg = clamp(1.0 - (s.z - max(s.x, s.y)), 0.0, 1.0);
    } else {
        kfg = clamp(luma(s), 0.0, 1.0);
    }
    kfg = clamp(kfg, 0.0, 1.0);
    // Kept away from the center, keyed out about it, the softness easing
    // both sides of the edge.
    let center = clamp(pf(3u), 0.0, 1.0);
    let tol = max(pf(4u), 0.0);
    let soft = max(pf(5u), 1e-4);
    let low = center - tol;
    let high = center + tol;
    let kept = max(1.0 - ss(low - soft, low, kfg), ss(high, high + soft, kfg));
    var alpha = clamp(kept, 0.0, 1.0);
    alpha = select(alpha, 1.0 - alpha, P.i.y == 1);
    // The screen's own color is taken back off what stays.
    var o = s;
    if pf(6u) > 0.0 && (P.i.x == 2 || P.i.x == 1) && length(key) > 1e-6 {
        let along = dot(s, kdir);
        let d = sqrt(max(dot(s, s) - along * along, 0.0));
        let closing = d * tan((90.0 - pf(7u) * 0.5) * 0.01745329);
        let shift = max(along - closing, 0.0) * clamp(pf(6u), 0.0, 1.0);
        o = max(s - kdir * shift, vec3<f32>(0.0));
    }
    return back(o, alpha);
}

// The matte monitor: what is partly see-through pushed toward half, so the
// eye can read it. f0: how hard it pulls (1 leaves the matte alone).
fn k_matte(p: vec2<i32>) -> vec4<f32> {
    let c = at0(p.x, p.y);
    let a = c.w;
    let slope = clamp(pf(0u), 0.0, 1.0);
    var o = a;
    if a > 1e-6 && a < 1.0 - 1e-6 {
        o = 0.5 + (a - 0.5) * slope;
    }
    return vec4<f32>(c.xyz, o);
}

// The color suppress: a color of the six taken out of the picture, by how
// much of it stands over the others, its amount kept for the matte.
// f0-5: how much of red, green, blue, cyan, magenta and yellow to take;
// i.x: the light kept where it was, i.y: what shows (0 the picture,
// 1 the map as the matte, 2 both).
fn k_suppress(p: vec2<i32>) -> vec4<f32> {
    let c = at0(p.x, p.y);
    let s = straight(c);
    let top = max(max(s.x, s.y), s.z);
    var o = s;
    // Yellow: green and red over blue.
    let sy = min(pf(5u) * (s.y - s.z), pf(5u) * (s.x - s.z));
    if s.y > s.z && s.x > s.z {
        o.y = o.y - max(sy, 0.0);
        o.x = o.x - max(sy, 0.0);
    }
    // Magenta: blue and red over green.
    let sm = min(pf(4u) * (s.z - s.y), pf(4u) * (s.x - s.y));
    if s.z > s.y && s.x > s.y {
        o.z = o.z - max(sm, 0.0);
        o.x = o.x - max(sm, 0.0);
    }
    // Cyan: green and blue over red.
    let sc = min(pf(3u) * (s.y - s.x), pf(3u) * (s.z - s.x));
    if s.y > s.x && s.z > s.x {
        o.y = o.y - max(sc, 0.0);
        o.z = o.z - max(sc, 0.0);
    }
    // And each of the three over the two others.
    if o.x > o.y && o.x > o.z {
        o.x = o.x - (o.x - max(o.y, o.z)) * pf(0u);
    }
    if o.y > o.z && o.y > o.x {
        o.y = o.y - (o.y - max(o.z, o.x)) * pf(1u);
    }
    if o.z > o.x && o.z > o.y {
        o.z = o.z - (o.z - max(o.x, o.y)) * pf(2u);
    }
    o = max(o, vec3<f32>(0.0));
    var sup = 0.0;
    if top > 1e-6 {
        sup = clamp((top - max(max(o.x, o.y), o.z)) / top, 0.0, 1.0);
    }
    if P.i.x == 1 {
        let lost = luma(s) - luma(o);
        o = o + vec3<f32>(lost);
    }
    if P.i.y == 1 {
        return back(s, sup);
    }
    if P.i.y == 2 {
        return back(o, sup);
    }
    return back(o, c.w);
}
