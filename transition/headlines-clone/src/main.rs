//! `headlines-clone` — builds a BananaV project that replays a
//! news-headlines recap 1:1: the band-wipe transitions, the background
//! media and the editable lower-third headlines.
//!
//! The crate holds no media and links nothing of BananaV: it emits the JSON
//! run script the program's command line takes (`bananav-cli run`, see
//! docs/agents.md), plus Track Motion keyframes through one `patch_project`
//! step. The clips themselves come from `media-tools/extract_clips.py`,
//! which cuts them out of the contributor's own recording.
//!
//! Without `--exec` the script is written and that is it: run it yourself
//! with `bananav-cli run headlines-clone.bvrun.json --save clone.bvproj`
//! from the folder that holds `media/`. With `--exec <bananav-cli>` the
//! crate drives the program directly, in two phases so the media ids are
//! read from the program's output instead of assumed.

mod edit;
mod script;

use std::path::{Path, PathBuf};
use std::process::Command;

struct Args {
    out: PathBuf,
    media_dir: PathBuf,
    exec: Option<PathBuf>,
    project_out: PathBuf,
    render: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        out: PathBuf::from("headlines-clone.bvrun.json"),
        media_dir: PathBuf::from("media"),
        exec: None,
        project_out: PathBuf::from("headlines-clone.bvproj"),
        render: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |what: &str| it.next().ok_or_else(|| format!("{what} needs a value"));
        match flag.as_str() {
            "--out" => args.out = value("--out")?.into(),
            "--media-dir" => args.media_dir = value("--media-dir")?.into(),
            "--exec" => args.exec = Some(value("--exec")?.into()),
            "--project-out" => args.project_out = value("--project-out")?.into(),
            "--render" => args.render = Some(value("--render")?.into()),
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            other => return Err(format!("unknown flag {other} (try --help)")),
        }
    }
    if args.render.is_some() && args.exec.is_none() {
        return Err("--render needs --exec (there is nothing to render with)".into());
    }
    Ok(args)
}

fn print_help() {
    println!(
        "headlines-clone — emit (and optionally run) the BananaV run script\n\
         that rebuilds the headlines recap 1:1.\n\n\
         Flags:\n\
           --out <file>         where the run script is written\n\
                                 (headlines-clone.bvrun.json)\n\
           --media-dir <dir>    the folder with the seven clips (media)\n\
           --exec <bananav>     also build the project: the BananaV program\n\
                                to call (`bananav-cli` on Windows, the\n\
                                AppImage or `bananav` elsewhere)\n\
           --project-out <file> the project to save (headlines-clone.bvproj)\n\
           --render <file>      render the built project to an MP4\n\n\
         Then open the project in BananaV and edit any headline: the\n\
         lower-third events on the `Lower thirds` track are Titles & Text."
    );
}

fn media_paths(media_dir: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    for seg in &edit::SEGMENTS {
        let p = media_dir.join(format!("{}.mp4", seg.id));
        if !p.is_file() {
            return Err(format!(
                "{} is missing: build the clips first (media-tools/extract_clips.py)",
                p.display()
            ));
        }
        paths.push(p.display().to_string());
    }
    Ok(paths)
}

fn write_json(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    std::fs::write(path, serde_json::to_string_pretty(value).unwrap())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Runs `bananav run <script> [<project>] --save <save>` and returns the
/// steps' printed outputs.
fn run_script(
    program: &Path,
    script: &Path,
    project: Option<&Path>,
    save: &Path,
) -> Result<Vec<serde_json::Value>, String> {
    let mut cmd = Command::new(program);
    cmd.arg("run").arg(script);
    if let Some(p) = project {
        cmd.arg(p);
    }
    cmd.arg("--save").arg(save);
    let out = cmd
        .output()
        .map_err(|e| format!("cannot start {}: {e}", program.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "{} exited with {}: {}{}",
            program.display(),
            out.status,
            stderr.trim(),
            if stdout.trim().is_empty() {
                String::new()
            } else {
                format!("\noutputs so far: {}", stdout.trim())
            }
        ));
    }
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).map_err(|e| {
        format!("the program's output is not the JSON array of results: {e}\n{stdout}")
    })?;
    parsed
        .as_array()
        .cloned()
        .ok_or_else(|| "the program's output is not a JSON array".to_string())
}

fn exec_build(args: &Args, program: &Path, media: &[String]) -> Result<(), String> {
    let work = std::env::temp_dir().join("headlines-clone-build");
    std::fs::create_dir_all(&work).map_err(|e| format!("{e}"))?;
    let probe = work.join("probe.bvrun.json");
    let tmp_project = work.join("probe.bvproj");
    let rest = work.join("rest.bvrun.json");

    // Phase 1: the tracks and the media, saved to a temporary project, so
    // the real media ids come back in the outputs.
    let probe_steps = script::probe_steps(media);
    write_json(&probe, &serde_json::Value::Array(probe_steps.clone()))?;
    println!("phase 1: {} (tracks and media)", probe.display());
    let outputs = run_script(program, &probe, None, &tmp_project)?;
    let import = outputs
        .iter()
        .find(|o| o.get("media").is_some())
        .ok_or_else(|| "no import_media output in the program's results".to_string())?;
    let media_ids: Vec<i64> = import["media"]
        .as_array()
        .ok_or_else(|| "import_media's output has no media list".to_string())?
        .iter()
        .map(|m| {
            m["id"]
                .as_i64()
                .ok_or_else(|| "a media entry without an id".to_string())
        })
        .collect::<Result<_, _>>()?;
    println!("media ids: {media_ids:?}");

    // Phase 2: everything else, addressed with the real ids.
    let mut steps = script::build_script(media);
    let probe_len = probe_steps.len();
    steps.drain(0..probe_len);
    script::renumber_media(&mut steps, &media_ids)?;
    write_json(&rest, &serde_json::Value::Array(steps))?;
    println!(
        "phase 2: {} (titles, bands, events, motion)",
        rest.display()
    );
    run_script(program, &rest, Some(&tmp_project), &args.project_out)?;
    println!("project saved: {}", args.project_out.display());

    if let Some(mp4) = &args.render {
        println!("rendering to {} …", mp4.display());
        let status = Command::new(program)
            .arg("render")
            .arg(&args.project_out)
            .arg(mp4)
            .arg("--overwrite")
            .status()
            .map_err(|e| format!("cannot start the render: {e}"))?;
        if !status.success() {
            return Err("the render did not finish".into());
        }
        println!("rendered: {}", mp4.display());
    }
    let _ = std::fs::remove_file(&tmp_project);
    Ok(())
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    let media = match media_paths(&args.media_dir) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    // The standalone script: deterministic media ids (9–15), every step in
    // one file.
    let steps = script::build_script(&media);
    if let Err(e) = write_json(&args.out, &serde_json::Value::Array(steps)) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
    println!(
        "wrote {} ({} steps). Run it with:\n  bananav-cli run {} --save {}",
        args.out.display(),
        1 + 6 + 1 + 24 + 12 + 7 + 7 + 1,
        args.out.display(),
        args.project_out.display()
    );

    if let Some(program) = &args.exec {
        if let Err(e) = exec_build(&args, program, &media) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
