//! Optical Flow resampling (the project's or an event's Resample mode):
//! the frame a media lacks made along the dense flow from its frame before
//! to its next ([`bv_track::flow::between`]), each pair's flow kept for the
//! frames that follow between the same two.

use std::sync::{Arc, Mutex};

use bv_core::{ImageRgbaF32, Tick};
use bv_track::flow::{Flow, FlowQuality, between, pictures_flow};

/// A pair of frames: the reader's owner, the next frame's instant and the
/// pictures' size.
type Key = (u64, Tick, u32, u32);

/// A flow and its scale ([`pictures_flow`]'s).
type Scaled = Arc<(Flow, [f32; 2])>;

/// A flow, and its bytes (`dx` and `dy`, four each a number).
type Sized = (Key, Scaled, u64);

/// The last flows worked out.
static FLOWS: Mutex<Vec<Sized>> = Mutex::new(Vec::new());

/// How many flows are kept (a few events resampled at once).
const KEPT: usize = 8;

/// At most this many bytes of flows: 192 MB on machines with room, a
/// sixteenth of the machine's memory on small ones (a phone's system ends
/// a program whose memory climbs).
const BYTES: u64 = 192 << 20;

fn room() -> u64 {
    bv_platform::cache_budget(BYTES)
}

/// The bytes of a flow worked out for pictures `w` × `h`.
fn bytes_of(flow: &Scaled) -> u64 {
    let f = &flow.0;
    (f.dx.len() + f.dy.len()) as u64 * size_of::<f32>() as u64
}

/// The picture `t` of the way from `a` to `b` (an owner's frames around
/// the instant shown, `b` the one at `next`) along their flow.
pub(crate) fn frame_between(
    owner: u64,
    next: Tick,
    a: &ImageRgbaF32,
    b: &ImageRgbaF32,
    t: f32,
) -> Vec<[f32; 4]> {
    let (w, h) = (a.width as usize, a.height as usize);
    let key = (owner, next, a.width, a.height);
    let kept = FLOWS.lock().ok().and_then(|f| {
        f.iter()
            .find(|(k, ..)| *k == key)
            .map(|(_, f, _)| Arc::clone(f))
    });
    let flow = kept.unwrap_or_else(|| {
        let made = Arc::new(pictures_flow(w, h, &a.data, &b.data, FlowQuality::Medium));
        if let Ok(mut f) = FLOWS.lock() {
            f.retain(|(k, ..)| *k != key);
            f.push((key, Arc::clone(&made), bytes_of(&made)));
            // The oldest go first, until the room fits both their count
            // and their bytes (a render works through thousands of pairs).
            let room = room();
            let mut bytes = f.iter().map(|(.., b)| *b).sum::<u64>();
            while (f.len() > KEPT || bytes > room) && !f.is_empty() {
                bytes -= f.remove(0).2;
            }
        }
        made
    });
    between(w, h, &a.data, &b.data, &flow, t)
}

/// Every flow worked out so far, let go: the flows of a finished job are
/// of no use to the next one.
pub fn clear_flows() {
    if let Ok(mut f) = FLOWS.lock() {
        f.clear();
    }
}
