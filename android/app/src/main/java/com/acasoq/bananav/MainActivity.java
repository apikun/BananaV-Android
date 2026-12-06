package com.acasoq.bananav;

import android.Manifest;
import android.app.Activity;
import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;

/** BananaV's start: the permissions the editor needs, then the editor
 *  itself (the system's NativeActivity running libbananav.so). */
public class MainActivity extends Activity {

    /** The permissions asked once, the first time BananaV starts: the
     *  user's media (videos, music, pictures), and the microphone for
     *  Transport › Record. */
    private static final int ASK = 1;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        ask();
        if (ready()) {
            startEditor();
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] names, int[] answers) {
        super.onRequestPermissionsResult(code, names, answers);
        // With or without every permission the editor starts: its file
        // dialog tells how to give more access, and the app's own folder
        // always works.
        if (code == ASK) {
            startEditor();
        }
    }

    /** Whether the media permissions are granted (the microphone is
     *  optional: recording asks for it when it is used). */
    private boolean ready() {
        if (Build.VERSION.SDK_INT >= 33) {
            return checkSelfPermission(Manifest.permission.READ_MEDIA_VIDEO) == PackageManager.PERMISSION_GRANTED
                || checkSelfPermission(Manifest.permission.READ_MEDIA_AUDIO) == PackageManager.PERMISSION_GRANTED
                || checkSelfPermission(Manifest.permission.READ_MEDIA_IMAGES) == PackageManager.PERMISSION_GRANTED;
        }
        return checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    /** Asks for what is missing. Android 11's "All files access" is not
     *  forced: the media permissions cover the user's videos, music and
     *  pictures, which is what an editor reads. */
    private void ask() {
        java.util.ArrayList<String> wants = new java.util.ArrayList<>();
        if (Build.VERSION.SDK_INT >= 33) {
            wants.add(Manifest.permission.READ_MEDIA_VIDEO);
            wants.add(Manifest.permission.READ_MEDIA_AUDIO);
            wants.add(Manifest.permission.READ_MEDIA_IMAGES);
        } else {
            wants.add(Manifest.permission.READ_EXTERNAL_STORAGE);
        }
        wants.add(Manifest.permission.RECORD_AUDIO);
        java.util.ArrayList<String> missing = new java.util.ArrayList<>();
        for (String w : wants) {
            if (checkSelfPermission(w) != PackageManager.PERMISSION_GRANTED) {
                missing.add(w);
            }
        }
        if (!missing.isEmpty()) {
            requestPermissions(missing.toArray(new String[0]), ASK);
        }
    }

    /** Starts the editor, handing it a file the system asked BananaV to
     *  open (a project tapped in the file manager), if one came. */
    private void startEditor() {
        Intent editor = new Intent(this, NativeActivity.class);
        Uri file = getIntent().getData();
        if (file != null) {
            editor.setData(file);
        }
        startActivity(editor);
        finish();
    }
}
