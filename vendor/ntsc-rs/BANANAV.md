# ntsc-rs, unchanged (BananaV's vendored copy)

A copy of [ntsc-rs](https://github.com/ntsc-rs/ntsc-rs)'s core crate
(`crates/ntscrs`, MIT, ISC or Apache-2.0, see `LICENSE-*`) at their commit
`54c6e8e07226ea8c9560698cfa81039c5728d3bb` (2026-12-07), taken as a path
dependency (`ntsc-rs` in the workspace's `Cargo.toml`, the `vendor`
directory itself kept out of the workspace as `egui_dock`'s and
`egui-winit`'s copies are). BananaV changed:

- `Cargo.toml` alone: the workspace's `[lints]` (this copy is not a member
  of BananaV's workspace) and the benchmark target. No line of the
  simulation's own code is touched.

BananaV's NTSC effect (`crates/effects/src/ntsc.rs`) is a wrapper of this
crate: its "easy" settings are the effect's parameters, and the frames
travel through `apply_effect_to_buffer` (straight RGBA, 8-bit, top-down).
Its thread pool (`Context::global`) is shared by every instance, as its
own OpenFX plug-in does.
