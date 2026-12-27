package io.github.rkfsociety.threadbloom;

import android.app.NativeActivity;
import android.os.Build;
import android.view.View;
import android.view.MotionEvent;
import android.view.HapticFeedbackConstants;
import android.view.SoundEffectConstants;
import android.view.WindowInsets;
import android.view.WindowInsetsController;

/** Keep the rack and toolbar clear of Android navigation and status bars. */
public final class BloomActivity extends NativeActivity {
    @Override public boolean dispatchTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_UP) {
            View decor = getWindow().getDecorView();
            // Android honors the user's system sound and vibration preferences.
            decor.playSoundEffect(SoundEffectConstants.CLICK);
            decor.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        }
        return super.dispatchTouchEvent(event);
    }
    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (!focused) return;
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controller.hide(WindowInsets.Type.systemBars());
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY |
                    View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
        }
    }
}
