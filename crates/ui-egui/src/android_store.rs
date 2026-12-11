//! Android: files written into the phone's shared storage — Documents,
//! Download, Movies and the rest — through the media store, the one door
//! the system leaves open. `std::fs` cannot write there since Android 11:
//! the project save was refused ("Permission denied") with no word of why,
//! and the file showed up nowhere. A path outside the app's own folders is
//! written as the media store's entry of the same place and name: the file
//! lands where the dialog pointed, in the phone's own file manager, next
//! to what the other apps made.
//!
//! The safe file's own story (written beside, put in place in one step)
//! has no folder to write a `.part` beside in: the media store's pending
//! state takes its role — an entry asked for stays invisible to every
//! other app until the writing is done and the pending state is cleared,
//! so a save half-way through leaves the file either whole or not there.
//! The `.bak` of the last save has no place here either (a file the media
//! store shows is a file the user sees): what the file held is rewritten
//! in place, as a save over another app's file is.
//!
//! Only Android 10 keeps this door (the media store's relative paths came
//! with it): below it the old filesystem write is tried, whose failure is
//! the honest one.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;
use std::os::fd::FromRawFd;
use std::path::Path;

use jni::{jni_sig, jni_str};

/// The shared storage's root, as every phone mounts it.
const ROOT: &str = "/storage/emulated/0";

/// Whether the shared storage's write is ours to take over: a path in the
/// phone's shared storage — every folder outside the app's own (`Android/`
/// holds the app's own files, which `std::fs` writes as it pleases) — from
/// Android 10 up, where plain writes there are refused.
pub(crate) fn takes_over(path: &Path) -> bool {
    if sdk() < 29 {
        return false;
    }
    let Ok(rest) = path.strip_prefix(ROOT) else {
        return false;
    };
    // A file at the storage's root has no folder to live in; the media
    // store wants one.
    let mut parts = rest.components();
    let in_app_folder = parts.next().is_some_and(|c| c.as_os_str() == "Android");
    !in_app_folder && parts.next().is_some()
}

/// The system's own Android version, asked once (a phone's Android does
/// not change under a running program). `0` when it cannot be asked, which
/// leaves the write to the filesystem, whose failure is the honest one.
fn sdk() -> i32 {
    static SDK: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *SDK.get_or_init(|| {
        let Some(app) = crate::android_app() else {
            return 0;
        };
        let vm_raw = app.vm_as_ptr();
        if vm_raw.is_null() {
            return 0;
        }
        // SAFETY: the virtual machine is the system's own, alive for as
        // long as the program is.
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm_raw.cast()) }) else {
            return 0;
        };
        vm.attach_current_thread(|env| -> Result<i32, jni::errors::Error> {
            env.exception_clear();
            let v = env.get_static_field(
                jni_str!("android/os/Build$VERSION"),
                jni_str!("SDK_INT"),
                jni_sig!("I"),
            )?;
            Ok(v.i()?)
        })
        .unwrap_or(0)
    })
}

fn not_written(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("{why}"))
}

/// `path` written whole, through the media store. A failure carries the
/// error kind the caller's message names it by.
pub(crate) fn write_shared(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let Some(app) = crate::android_app() else {
        return Err(not_written("the activity is not here"));
    };
    let vm_raw = app.vm_as_ptr();
    let activity_raw = app.activity_as_ptr();
    if vm_raw.is_null() || activity_raw.is_null() {
        return Err(not_written("the activity is not here"));
    }
    // SAFETY: the virtual machine and the activity are the system's own,
    // alive for as long as the program is.
    let vm = unsafe { jni::JavaVM::from_raw(vm_raw.cast()) };
    let written = vm.attach_current_thread(|env| {
        let outcome = write_one(env, activity_raw, path, bytes);
        // An exception a failed call left would refuse every later JNI
        // call on this thread — the editor runs on it.
        if outcome.is_err() {
            env.exception_clear();
        }
        outcome
    });
    match written {
        Ok(r) => r,
        Err(_) => Err(not_written("the call to the system failed")),
    }
}

/// The whole of the writing, the body of [`write_shared`] (every failing
/// call here leaves its exception for the caller to clear).
fn write_one<'local>(
    env: &mut jni::Env<'local>,
    activity_raw: *mut c_void,
    path: &Path,
    bytes: &[u8],
) -> io::Result<()> {
    // A leftover exception would refuse these calls.
    env.exception_clear();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| not_written("no file name"))?;
    let folder = path
        .parent()
        .and_then(|p| p.strip_prefix(ROOT).ok())
        .map(|p| {
            let mut s = p.to_string_lossy().into_owned();
            s.push('/');
            s
        })
        .filter(|s| s != "/")
        .ok_or_else(|| not_written("outside the shared storage's folders"))?;
    // SAFETY: the activity instance the window library keeps.
    let activity = unsafe { jni::objects::JObject::from_raw(env, activity_raw.cast()) };
    let resolver = env
        .call_method(
            &activity,
            jni_str!("getContentResolver"),
            jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?
        .l()?;
    let files = uri(env, "content://media/external/file")?;
    // The file the folder and name already name, if the store has one and
    // it is ours: rewritten in place, the save's second time saving to the
    // same place. One that another app made is not ours to write — the
    // open below is refused, and a new entry is made instead (the store
    // names it `name (1)` itself).
    if let Some(found) = entry(env, &resolver, &files, &folder, &name)?
        && let Ok(out) = open_output(env, &resolver, &found)
    {
        return write_out(out, bytes);
    }
    env.exception_clear();
    let made = insert(env, &resolver, &files, &folder, &name)?;
    let written = (|| {
        let out = open_output(env, &resolver, &made)?;
        write_out(out, bytes)?;
        // The writing is done: the entry shown, the file whole or not
        // there until now.
        let zero = boxed_int(env, 0)?;
        let values = env.new_object(
            jni_str!("android/content/ContentValues"),
            jni_sig!("()V"),
            &[],
        )?;
        env.call_method(
            &values,
            jni_str!("put"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/Integer;)V"),
            &[key(env, "is_pending")?, jni::JValue::Object(&zero)],
        )?;
        let null = jni::objects::JObject::null();
        env.call_method(
            &resolver,
            jni_str!("update"),
            jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I"),
            &[
                jni::JValue::Object(&made_uri(env, &made)?),
                jni::JValue::Object(&values),
                jni::JValue::Object(&null),
                jni::JValue::Object(&null),
            ],
        )?;
        Ok(())
    })();
    if written.is_err() {
        // An entry asked for and not finished: taken away, so the user is
        // not left with a file that holds half of nothing.
        env.exception_clear();
        let null = jni::objects::JObject::null();
        let _ = env.call_method(
            &resolver,
            jni_str!("delete"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I"),
            &[
                jni::JValue::Object(&made_uri(env, &made)?),
                jni::JValue::Object(&null),
                jni::JValue::Object(&null),
            ],
        );
        env.exception_clear();
        return written;
    }
    Ok(())
}

/// The media store's entry for `folder`'s file `name`, when there is one:
/// its content address as the code asked it (`content://…/file/123`).
fn entry<'local>(
    env: &mut jni::Env<'local>,
    resolver: &jni::objects::JObject<'local>,
    files: &jni::objects::JObject<'local>,
    folder: &str,
    name: &str,
) -> io::Result<Option<String>> {
    let null = jni::objects::JObject::null();
    let id_column = env.new_string("_id")?;
    let columns = env.new_object_array(1, jni_str!("java/lang/String"), &id_column)?;
    let selection = env.new_string("relative_path=? AND _display_name=?")?;
    let folder_j = env.new_string(folder)?;
    let name_j = env.new_string(name)?;
    let args = env.new_object_array(2, jni_str!("java/lang/String"), &null)?;
    env.set_object_array_element(&args, 0, &folder_j)?;
    env.set_object_array_element(&args, 1, &name_j)?;
    let cursor = env
        .call_method(
            resolver,
            jni_str!("query"),
            jni_sig!("(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
            &[
                jni::JValue::Object(files),
                jni::JValue::Object(&columns),
                jni::JValue::Object(&selection),
                jni::JValue::Object(&args),
                jni::JValue::Object(&null),
            ],
        )?
        .l()?;
    let started = env
        .call_method(&cursor, jni_str!("moveToFirst"), jni_sig!("()Z"), &[])?
        .z()?;
    let found = if started {
        let id = env
            .call_method(
                &cursor,
                jni_str!("getString"),
                jni_sig!("(I)Ljava/lang/String;"),
                &[jni::JValue::Int(0)],
            )?
            .l()?;
        let id = env.cast_local::<jni::objects::JString<'_>>(id)?;
        Some(format!("content://media/external/file/{}", id.to_string()))
    } else {
        None
    };
    env.call_method(&cursor, jni_str!("close"), jni_sig!("()V"), &[])?;
    Ok(found)
}

/// A new media store entry, asked for while it is written: its address
/// (`content://…/file/…`), its folder and name, and the kind of file the
/// extension names.
fn insert<'local>(
    env: &mut jni::Env<'local>,
    resolver: &jni::objects::JObject<'local>,
    files: &jni::objects::JObject<'local>,
    folder: &str,
    name: &str,
) -> io::Result<String> {
    let values = env.new_object(
        jni_str!("android/content/ContentValues"),
        jni_sig!("()V"),
        &[],
    )?;
    let one = boxed_int(env, 1)?;
    let name_j = env.new_string(name)?;
    let folder_j = env.new_string(folder)?;
    let mime_j = env.new_string(mime_of(name))?;
    for (key, value) in [("_display_name", &name_j), ("relative_path", &folder_j), ("mime_type", &mime_j)] {
        let key_j = env.new_string(key)?;
        env.call_method(
            &values,
            jni_str!("put"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[jni::JValue::Object(&key_j), jni::JValue::Object(value)],
        )?;
    }
    env.call_method(
        &values,
        jni_str!("put"),
        jni_sig!("(Ljava/lang/String;Ljava/lang/Integer;)V"),
        &[key(env, "is_pending")?, jni::JValue::Object(&one)],
    )?;
    let made = env
        .call_method(
            resolver,
            jni_str!("insert"),
            jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
            &[jni::JValue::Object(files), jni::JValue::Object(&values)],
        )?
        .l()?;
    if env.is_same_object(&made, jni::objects::JObject::null())? {
        return Err(not_written("the media store refused the entry"));
    }
    Ok(address(env, &made)?)
}

/// The entry's address as the rest of this module reads it: its
/// `content://` string, from the system's Uri object.
fn address<'local>(
    env: &mut jni::Env<'local>,
    uri: &jni::objects::JObject<'local>,
) -> io::Result<String> {
    let text = env
        .call_method(
            uri,
            jni_str!("toString"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let text = env.cast_local::<jni::objects::JString<'_>>(text)?;
    Ok(text.to_string())
}

/// The system's Uri of an address string.
fn uri<'local>(
    env: &mut jni::Env<'local>,
    address: &str,
) -> io::Result<jni::objects::JObject<'local>> {
    let address = env.new_string(address)?;
    Ok(env
        .call_static_method(
            jni_str!("android/net/Uri"),
            jni_str!("parse"),
            jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
            &[jni::JValue::from(&address)],
        )?
        .l()?)
}

/// `content://…` as a Uri object again, for the entry's address string.
fn made_uri<'local>(
    env: &mut jni::Env<'local>,
    address: &str,
) -> io::Result<jni::objects::JObject<'local>> {
    uri(env, address)
}

fn key<'local>(
    env: &mut jni::Env<'local>,
    key: &str,
) -> io::Result<jni::objects::JString<'local>> {
    Ok(env.new_string(key)?)
}

fn boxed_int<'local>(
    env: &mut jni::Env<'local>,
    value: i32,
) -> io::Result<jni::objects::JObject<'local>> {
    Ok(env
        .call_static_method(
            jni_str!("java/lang/Integer"),
            jni_str!("valueOf"),
            jni_sig!("(I)Ljava/lang/Integer;"),
            &[jni::JValue::Int(value)],
        )?
        .l()?)
}

/// The stream to write the entry's contents with, whole: a file over the
/// system's descriptor, truncated (`wt`), closed when dropped.
fn open_output<'local>(
    env: &mut jni::Env<'local>,
    resolver: &jni::objects::JObject<'local>,
    address: &str,
) -> io::Result<std::fs::File> {
    let uri_obj = uri(env, address)?;
    let mode = env.new_string("wt")?;
    let pfd = env
        .call_method(
            resolver,
            jni_str!("openFileDescriptor"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;"),
            &[jni::JValue::from(&uri_obj), jni::JValue::from(&mode)],
        )?
        .l()?;
    let fd = env
        .call_method(&pfd, jni_str!("getFd"), jni_sig!("()I"), &[])?
        .i()?;
    // The descriptor is the parcel's; ours is a copy of it, closed when
    // the writing is done (the file's own drop).
    // SAFETY: a descriptor number the system just handed out.
    Ok(unsafe { std::fs::File::from_raw_fd(libc::dup(fd)) })
}

/// The whole of the bytes, on the disk before the entry is shown.
fn write_out(mut file: std::fs::File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

/// The kind of file the extension names, as the media store wants it.
fn mime_of(name: &str) -> String {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "veg" | "bvproj" | "json" | "txt" | "xml" => "application/octet-stream",
        _ => "application/octet-stream",
    }
    .to_string()
}
