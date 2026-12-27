package io.github.rkfsociety.threadbloom;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.Intent;
import android.content.ActivityNotFoundException;
import android.net.Uri;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.widget.TextView;
import android.view.Gravity;
import java.io.IOException;

/** Launcher shortcut. Only the system picker can supply a document. */
public final class ImportActivity extends Activity {
    private static final int PICK = 1;
    private static native boolean acceptLevel(int ownedFd);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state == null) {
            Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/json");
            try {
                startActivityForResult(pick, PICK);
            } catch (ActivityNotFoundException error) {
                complete(false);
            }
        }
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK || result != RESULT_OK || data == null || data.getData() == null) {
            finish();
            return;
        }
        Uri uri = data.getData();
        new Thread(() -> {
            boolean accepted;
            try (ParcelFileDescriptor file = getContentResolver().openFileDescriptor(uri, "r")) {
                System.loadLibrary("thread_game");
                accepted = file != null && acceptLevel(file.detachFd());
            } catch (IOException | SecurityException error) {
                accepted = false;
            }
            final boolean ok = accepted;
            runOnUiThread(() -> complete(ok));
        }, "level-import").start();
    }

    private void complete(boolean accepted) {
        if (accepted) {
            startActivity(new Intent(this, NativeActivity.class)
                    .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP));
        } else {
            TextView message = new TextView(this);
            message.setText(R.string.import_error);
            message.setGravity(Gravity.CENTER);
            message.setTextSize(20);
            message.setOnClickListener(v -> finish());
            setContentView(message);
            return;
        }
        finish();
    }
}
