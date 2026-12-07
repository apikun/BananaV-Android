package com.acasoq.bananav;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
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

    @Override
    protected void onResume() {
        super.onResume();
        hideBars();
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

    /** Opens the system's picker of documents (the media picker among
     *  them): `mimesCsv` holds the kinds of files to show, `several`
     *  whether more than one may come back. The answers reach the editor
     *  through {@link #nativePicked}. */
    public void pick(String mimesCsv, boolean several) {
        Intent want = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        want.addCategory(Intent.CATEGORY_OPENABLE);
        want.setType("*/*");
        if (!mimesCsv.isEmpty()) {
            want.putExtra(Intent.EXTRA_MIME_TYPES, mimesCsv.split(","));
        }
        want.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, several);
        startActivityForResult(want, PICK);
    }

    /** The picker's answer: the documents picked (none when it was
     *  cancelled), handed to the editor's library. */
    @Override
    public void onActivityResult(int code, int answer, Intent data) {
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
                        uris.add(u.toString());
                    }
                }
            } else if (data.getData() != null) {
                uris.add(data.getData().toString());
            }
        }
        nativePicked(uris.toArray(new String[0]));
    }

    /** The picker's answers, handed to the editor's library (see
     *  file_dialog.rs's picker module). */
    private static native void nativePicked(String[] uris);
}
