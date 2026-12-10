package com.acasoq.bananav;

import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/** The editor's window: the whole screen — the system's bars (battery,
 *  time, the navigation buttons) hidden while the editor works, and back
 *  with a swipe from an edge for a moment —, the screen kept awake while
 *  a render or a recording runs, the navigation bar's back button
 *  given to the editor as Escape, which its dialogs answer to, instead
 *  of leaving BananaV, and the system's own picker of files (the media
 *  picker among them) opened when the editor asks for one. */
public class EditorActivity extends NativeActivity {

    /** The code the picker's answers come back under. */
    private static final int PICK = 2;

    /** The tag of the lifecycle's breadcrumbs (logcat): if a phone ever
     *  dies coming back from the picker again, the last line says where
     *  it was (0.4.x lost the app this way once, with nothing said). */
    private static final String TAG = "BananaV";

    /** The code the storage read's ask comes back under. */
    private static final int STORAGE = 3;

    static {
        // The library is in the classloader's table of native libraries
        // only when Java loads it: NativeActivity's own load (the
        // lib_name meta-data) is a bare dlopen, and a native call this
        // activity declares is then found by no rule of the runtime —
        // the ask at the opening of 0.4.15 died exactly so (the
        // emulator's record: UnsatisfiedLinkError at onResume, the
        // symbol present in the file yet found by nothing). Java's own
        // load registers the same file, and the calls resolve.
        System.loadLibrary("bananav");
    }

    /** Whether the storage read's ask is already up (one ask, not one
     *  a resume brings again). */
    private boolean storageAsked;

    @Override
    protected void onResume() {
        super.onResume();
        android.util.Log.i(TAG, "editor onResume");
        hideBars();
        // The storage read, at every opening until it stands: the
        // phone's folders (DCIM, Download and the rest) list only with
        // it, and BananaV's own dialog of files offers them.
        askStorage();
    }

    @Override
    protected void onPause() {
        android.util.Log.i(TAG, "editor onPause");
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        android.util.Log.i(TAG, "editor onDestroy");
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            hideBars();
        }
    }

    /** Hides the status bar and the navigation bar, whatever Android's
     *  version takes, and keeps the screen awake (a render or a
     *  recording must not be cut short by a nap). */
    private void hideBars() {
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        View root = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = root.getWindowInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            root.setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    /** The navigation bar's back button: Escape to the editor (its
     *  dialogs close on Escape); on the main screen Escape does nothing,
     *  so back never leaves BananaV in the middle of work. */
    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (code == KeyEvent.KEYCODE_BACK) {
            dispatchKeyEvent(new KeyEvent(event.getAction(), KeyEvent.KEYCODE_ESCAPE));
            return true;
        }
        return super.onKeyDown(code, event);
    }

    /** The storage read, asked of the user when it does not stand: the
     *  phone's folders (DCIM, Download and the rest) list only with it,
     *  whatever the manifest declares. Answers true when the read
     *  stands, false while the ask is up. Nothing is called back into
     *  the editor's library from here — the editor's dialogs ask the
     *  state themselves ({@link #storageState}) — a call into the
     *  library this early, before its event loop runs, is what a
     *  program is not to do. */
    public boolean askStorage() {
        String[] want = mediaReads();
        for (String w : want) {
            if (checkSelfPermission(w) != PackageManager.PERMISSION_GRANTED) {
                if (!storageAsked) {
                    storageAsked = true;
                    requestPermissions(want, STORAGE);
                }
                return false;
            }
        }
        return true;
    }

    /** The read kinds the system takes: the media three on Android 13
     *  and up, the storage read before that. */
    private String[] mediaReads() {
        if (Build.VERSION.SDK_INT >= 33) {
            return new String[] {
                android.Manifest.permission.READ_MEDIA_VIDEO,
                android.Manifest.permission.READ_MEDIA_IMAGES,
                android.Manifest.permission.READ_MEDIA_AUDIO };
        }
        return new String[] { android.Manifest.permission.READ_EXTERNAL_STORAGE };
    }

    /** The storage read's state, asked of the editor's dialogs (they
     *  call it once, from their own frames): 0 granted, 1 the ask up,
     *  2 refused. No ask is raised here. */
    public int storageState() {
        for (String w : mediaReads()) {
            if (checkSelfPermission(w) != PackageManager.PERMISSION_GRANTED) {
                return storageAsked ? 1 : 2;
            }
        }
        return 0;
    }

    /** The storage read's answer: granted (any one kind of the media on
     *  Android 13 and up counts — video alone lists the phone's videos
     *  still), handed to the editor. */
    @Override
    public void onRequestPermissionsResult(int code, String[] kinds, int[] given) {
        super.onRequestPermissionsResult(code, kinds, given);
        if (code != STORAGE) {
            return;
        }
        boolean any = false;
        for (int g : given) {
            if (g == PackageManager.PERMISSION_GRANTED) {
                any = true;
                break;
            }
        }
        nativePermission(any);
    }

    /** Opens the system's picker: asks of pictures and videos alone go
     *  to the photo picker (the system's grid of the phone's media —
     *  nothing of the storage asked of the user), everything else
     *  (sound, mixed asks, saves, folders) to the picker of documents.
     *  `mimesCsv` holds the kinds of files to show, `several` whether
     *  more than one may come back. The answers reach the editor
     *  through {@link #nativePicked}. */
    public void pick(String mimesCsv, boolean several) {
        String[] mimes = mimesCsv.isEmpty() ? new String[0] : mimesCsv.split(",");
        boolean mediaOnly = mimes.length > 0;
        for (String m : mimes) {
            if (!m.startsWith("video/") && !m.startsWith("image/")) {
                mediaOnly = false;
                break;
            }
        }
        if (mediaOnly) {
            // The photo picker, whatever the system's age: it is a
            // system activity from Android 13 on, and a module Google
            // Play services installs on 11 and 12 (and older, with the
            // manifest's ModuleDependencies entry) — where there is
            // none, the asking itself throws and the picker of
            // documents takes over. Without a narrowed type it shows
            // pictures and videos both; with one, that kind alone.
            Intent photo = new Intent("android.provider.action.PICK_IMAGES");
            if (mimes.length == 1) {
                photo.setType(mimes[0]);
            } else {
                photo.setType("*/*");
            }
            if (several && Build.VERSION.SDK_INT >= 33) {
                photo.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX,
                    MediaStore.getPickImagesMaxLimit());
            }
            try {
                startActivityForResult(photo, PICK);
                return;
            } catch (Exception noPhotoPicker) {
                // This device offers none: the picker of documents takes
                // over.
            }
        }
        Intent want = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        want.addCategory(Intent.CATEGORY_OPENABLE);
        want.setType("*/*");
        if (mimes.length > 0) {
            want.putExtra(Intent.EXTRA_MIME_TYPES, mimes);
        }
        want.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, several);
        startActivityForResult(want, PICK);
    }

    /** The editor as a share's target: another app hands documents over
     *  ("Share" in a files' app or a gallery — Android's way of getting a
     *  file from one app to another; a drag between windows is a View
     *  mechanism this native window has no views for). The documents
     *  reach the editor's library through {@link #nativeDropped}, which
     *  copies them into its own storage and imports them. */
    @Override
    protected void onCreate(android.os.Bundle state) {
        super.onCreate(state);
        handCodePaths();
        handedOver(getIntent());
    }

    /** Where the system lets this program load code from: its own
     *  libraries' folder and its package, whose uncompressed
     *  `lib/<abi>/` entries the loader opens by `package!/lib/<abi>/name`
     *  (a phone has no plug-in folders, so plug-ins ship in the package).
     *  The editor's plug-in hosts look there (see the plug-ins'
     *  preferences). */
    private void handCodePaths() {
        try {
            android.content.pm.ApplicationInfo info = getApplicationInfo();
            String abi = android.os.Build.SUPPORTED_ABIS.length > 0
                    ? android.os.Build.SUPPORTED_ABIS[0]
                    : "";
            nativePluginPaths(info.nativeLibraryDir, info.sourceDir, abi);
        } catch (Throwable t) {
            android.util.Log.w("BananaV", "the code paths could not be read", t);
        }
    }

    /** The code paths, handed to the editor's library (see
     *  file_dialog.rs). */
    private static native void nativePluginPaths(
            String libraryDir, String packagePath, String abi);

    /** A share arriving while the editor runs (the activity is single):
     *  it comes to the front and takes the documents. */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        handedOver(intent);
    }

    /** The documents a share carried (none for a plain start). */
    private void handedOver(Intent intent) {
        if (intent == null) {
            return;
        }
        String action = intent.getAction();
        java.util.ArrayList<String> uris = new java.util.ArrayList<>();
        if (Intent.ACTION_SEND.equals(action)) {
            android.os.Parcelable carried = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (carried instanceof Uri) {
                uris.add(carried.toString());
            }
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            java.util.ArrayList<? extends android.os.Parcelable> carried =
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (carried != null) {
                for (android.os.Parcelable p : carried) {
                    if (p instanceof Uri) {
                        uris.add(p.toString());
                    }
                }
            }
        }
        if (!uris.isEmpty()) {
            nativeDropped(uris.toArray(new String[0]));
        }
    }

    /** The picker's answer: the documents picked (none when it was
     *  cancelled), handed to the editor's library. */
    @Override
    public void onActivityResult(int code, int answer, Intent data) {
        android.util.Log.i(TAG, "picker came back: " + code + " / " + answer);
        super.onActivityResult(code, answer, data);
        if (code != PICK) {
            return;
        }
        java.util.ArrayList<String> uris = new java.util.ArrayList<>();
        if (answer == RESULT_OK && data != null) {
            if (data.getClipData() != null) {
                for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                    Uri u = data.getClipData().getItemAt(i).getUri();
                    if (u != null) {
                        keepReadable(u);
                        uris.add(u.toString());
                    }
                }
            } else if (data.getData() != null) {
                keepReadable(data.getData());
                uris.add(data.getData().toString());
            }
        }
        nativePicked(uris.toArray(new String[0]));
    }

    /** Keeps a picked document readable for as long as the system gives
     *  it: the picker of documents' grants can be persisted (a program
     *  stopped and started again reads its documents still), and this
     *  takes that. The photo picker's grants are not persistable — its
     *  asking refuses — and BananaV copies its files in at once anyway;
     *  the refusal is swallowed. */
    private void keepReadable(Uri uri) {
        try {
            getContentResolver().takePersistableUriPermission(uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } catch (Exception notPersistable) {
            // The photo picker's, or a provider that persists nothing:
            // the copy already made is what matters.
        }
    }

    /** The picker's answers, handed to the editor's library (see
     *  file_dialog.rs's picker module). */
    private static native void nativePicked(String[] uris);

    /** A drop's documents from another app, handed to the editor's
     *  library the same way (see file_dialog.rs's picker module). */
    private static native void nativeDropped(String[] uris);

    /** The storage read's answer, handed to the editor (see
     *  file_dialog.rs's picker module): the phone's folders open with
     *  it. */
    private static native void nativePermission(boolean granted);
}
