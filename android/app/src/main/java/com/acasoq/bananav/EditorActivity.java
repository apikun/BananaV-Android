package com.acasoq.bananav;

import android.app.NativeActivity;
import android.os.Build;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/** The editor's window: the whole screen — the system's bars (battery,
 *  time, the navigation buttons) hidden while the editor works, and back
 *  with a swipe from an edge for a moment —, the screen kept awake while
 *  a render or a recording runs, and the navigation bar's back button
 *  given to the editor as Escape, which its dialogs answer to, instead
 *  of leaving BananaV. */
public class EditorActivity extends NativeActivity {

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
}
