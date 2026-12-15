# bv-chimera

The engine of [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth) by
Jameson Hodge — a physical-modelling voice synthesizer (lungs, vocal folds,
vocal tract, lips, nose), every sound simulated, none sampled — vendored into
BananaV under its MIT license (see `LICENSE`; upstream's `README.md` is kept
as `README.upstream.md`).

The only changes from upstream's `crates/chimera` are the packaging: this
`Cargo.toml` (a standalone crate named `bv-chimera` instead of the workspace
member `chimera`) and the tests' removal, for the golden fixtures stayed
upstream. The source under `src/` is upstream's untouched, so its
determinism notes apply: no I/O, no global mutable state, `libm` math, voices
`Send`, nothing allocated while rendering.

BananaV uses it for the **Chimera Voice** audio effect (the Mixing Console's
hidden plug-in, shown when dev mode is unlocked in Options › Preferences):
the sound's pitch drives the voice's f0 and the sound's level its breath
gate, so whatever sings into it, the simulated airway sings back.
