package org.mumina.app;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.RectF;
import android.graphics.SurfaceTexture;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.util.Size;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.OrientationEventListener;
import android.view.ScaleGestureDetector;
import android.view.TextureView;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The camera inside Mumina: one photo or one video, which goes to the message being written
 * ({@link #PATH} in the result). {@link CameraShooter} does the work.
 */
public final class CameraActivity extends Activity
        implements TextureView.SurfaceTextureListener, CameraShooter.Listener {
    static final String PATH = "path";
    private static final int PERMISSIONS = 1;

    private CameraShooter camera;
    private FrameLayout stage;
    private TextureView view;
    private TextView message, clock, zoom;
    private TextView photoTab, videoTab;
    private CameraButton shutter, flip, flash, close;
    private OrientationEventListener orientation;
    /** How the phone is held, clockwise from upright: 0, 90, 180 or 270. */
    private int held;
    private boolean started, asked, finished;

    static File folder(Activity activity) { return new File(activity.getCacheDir(), "camera"); }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        camera = new CameraShooter(this, folder(this), this);
        build();
        orientation = new OrientationEventListener(this) {
            @Override public void onOrientationChanged(int degrees) {
                if (degrees == ORIENTATION_UNKNOWN) return;
                int next = (degrees + 45) / 90 * 90 % 360;
                // Stay where it is in between, or it flickers at 45 degrees.
                int away = Math.abs(degrees - held);
                if (next != held && Math.min(away, 360 - away) > 60) {
                    held = next;
                    for (View v : new View[]{flip, flash, close, clock}) v.animate().rotation(upright()).setDuration(150);
                }
            }
        };
    }

    private float upright() { return held == 270 ? 90 : held == 90 ? -90 : held; }

    // ---- Layout -------------------------------------------------------------------------------

    private int dp(float v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    private void build() {
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        stage = new FrameLayout(this);
        view = new TextureView(this);
        view.setSurfaceTextureListener(this);
        stage.addView(view, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        stage.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            if (r - l != or - ol || b - t != ob - ot) v.post(this::place);
        });
        root.addView(stage, new FrameLayout.LayoutParams(-1, -1));

        message = label(15);
        message.setGravity(Gravity.CENTER);
        message.setPadding(dp(28), 0, dp(28), 0);
        root.addView(message, new FrameLayout.LayoutParams(-1, -2, Gravity.CENTER));
        zoom = label(15);
        zoom.setAlpha(0);

        LinearLayout top = new LinearLayout(this);
        close = new CameraButton(this, CameraButton.CLOSE, "Close the camera", v -> leave());
        flash = new CameraButton(this, CameraButton.FLASH, "Flash", v -> nextFlash());
        clock = label(16);
        clock.setGravity(Gravity.CENTER);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.addView(close, new LinearLayout.LayoutParams(dp(48), dp(48)));
        top.addView(clock, new LinearLayout.LayoutParams(0, -2, 1));
        top.addView(flash, new LinearLayout.LayoutParams(dp(48), dp(48)));

        LinearLayout bottom = new LinearLayout(this);
        bottom.setOrientation(LinearLayout.VERTICAL);
        bottom.setGravity(Gravity.CENTER_HORIZONTAL);
        LinearLayout tabs = new LinearLayout(this);
        // Readable over any picture.
        GradientDrawable behind = new GradientDrawable();
        behind.setColor(0x90000000);
        behind.setCornerRadius(dp(22));
        tabs.setBackground(behind);
        photoTab = tab("Photo", false);
        videoTab = tab("Video", true);
        tabs.addView(photoTab);
        tabs.addView(videoTab);
        bottom.addView(zoom, new LinearLayout.LayoutParams(-2, -2));
        LinearLayout.LayoutParams above = new LinearLayout.LayoutParams(-2, -2);
        above.bottomMargin = dp(6);
        bottom.addView(tabs, above);
        FrameLayout buttons = new FrameLayout(this);
        shutter = new CameraButton(this, CameraButton.SHUTTER, "Take a photo", v -> shoot());
        flip = new CameraButton(this, CameraButton.FLIP, "Switch between front and rear camera", v -> {
            camera.flip();
            refresh();
        });
        buttons.addView(shutter, new FrameLayout.LayoutParams(dp(76), dp(76), Gravity.CENTER));
        FrameLayout.LayoutParams side = new FrameLayout.LayoutParams(dp(52), dp(52), Gravity.CENTER);
        side.leftMargin = dp(120);
        buttons.addView(flip, side);
        LinearLayout.LayoutParams row = new LinearLayout.LayoutParams(-1, dp(92));
        row.bottomMargin = dp(14);
        bottom.addView(buttons, row);

        FrameLayout controls = new FrameLayout(this);
        controls.addView(top, new FrameLayout.LayoutParams(-1, dp(56), Gravity.TOP));
        controls.addView(bottom, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));
        root.addView(controls, new FrameLayout.LayoutParams(-1, -1));
        controls.setOnApplyWindowInsetsListener((v, insets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            } else {
                v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                        insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            }
            return insets;
        });
        ScaleGestureDetector pinch = new ScaleGestureDetector(this,
                new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                    @Override public boolean onScale(ScaleGestureDetector d) {
                        zoom.setText(String.format(Locale.ROOT, "%.1f×", camera.zoomBy(d.getScaleFactor())));
                        zoom.animate().cancel();
                        zoom.setAlpha(1);
                        zoom.animate().alpha(0).setStartDelay(900).setDuration(200);
                        return true;
                    }
                });
        root.setOnTouchListener((v, e) -> {
            pinch.onTouchEvent(e);
            if (e.getAction() == MotionEvent.ACTION_UP) v.performClick();
            return true;
        });
        setContentView(root, new ViewGroup.LayoutParams(-1, -1));
        refresh();
    }

    private TextView label(float size) {
        TextView text = new TextView(this);
        text.setTextColor(Color.WHITE);
        text.setTextSize(size);
        text.setShadowLayer(4, 0, 1, Color.BLACK);
        return text;
    }

    private TextView tab(String name, boolean video) {
        TextView tab = label(15);
        tab.setText(name);
        tab.setGravity(Gravity.CENTER);
        tab.setPadding(dp(20), dp(12), dp(20), dp(12));
        tab.setOnClickListener(v -> {
            camera.setVideo(video);
            refresh();
            if (video && !allowed(Manifest.permission.RECORD_AUDIO))
                requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, PERMISSIONS);
        });
        return tab;
    }

    private void refresh() {
        boolean video = camera.isVideo(), on = camera.isRecording();
        for (TextView tab : new TextView[]{photoTab, videoTab}) {
            boolean chosen = (tab == videoTab) == video;
            tab.setTextColor(chosen ? 0xff82c4ff : 0xffe0e0e0);
            tab.setTypeface(null, chosen ? android.graphics.Typeface.BOLD : android.graphics.Typeface.NORMAL);
            tab.setSelected(chosen);
        }
        ((View) photoTab.getParent()).setVisibility(on ? View.INVISIBLE : View.VISIBLE);
        shutter.show(video ? on ? CameraButton.STOP : CameraButton.RECORD : CameraButton.SHUTTER,
                video ? on ? "Stop recording" : "Start recording" : "Take a photo");
        flip.setVisibility(!on && camera.hasOtherSide() ? View.VISIBLE : View.INVISIBLE);
        flash.setVisibility(camera.hasFlash() ? View.VISIBLE : View.INVISIBLE);
        int light = camera.flash();
        flash.show(light == CameraShooter.FLASH_ON ? CameraButton.FLASH
                : light == CameraShooter.FLASH_AUTO ? CameraButton.FLASH_AUTO : CameraButton.FLASH_OFF,
                light == CameraShooter.FLASH_ON ? "Flash is on"
                : light == CameraShooter.FLASH_AUTO ? "Flash is automatic" : "Flash is off");
        if (!on) clock.setText("");
    }

    /** The picture in its own shape, as large as it fits, also on tablets held sideways. */
    @SuppressWarnings("deprecation")
    private void place() {
        Size size = camera.previewSize();
        int w = stage.getWidth(), h = stage.getHeight();
        if (size == null || w == 0 || h == 0) return;
        int turned = getWindowManager().getDefaultDisplay().getRotation();
        // The sensor lies across an upright phone.
        boolean across = (camera.sensorTurn() % 180 != 0) == (turned % 2 == 0);
        float pw = across ? size.getHeight() : size.getWidth();
        float ph = across ? size.getWidth() : size.getHeight();
        float scale = Math.min(w / pw, h / ph);
        FrameLayout.LayoutParams p = (FrameLayout.LayoutParams) view.getLayoutParams();
        p.width = Math.round(pw * scale);
        p.height = Math.round(ph * scale);
        view.setLayoutParams(p);
        Matrix matrix = new Matrix();
        if (turned % 2 == 1) {
            RectF seen = new RectF(0, 0, p.width, p.height);
            RectF buffer = new RectF(0, 0, p.height, p.width);
            buffer.offset(seen.centerX() - buffer.centerX(), seen.centerY() - buffer.centerY());
            matrix.setRectToRect(seen, buffer, Matrix.ScaleToFit.FILL);
            matrix.postRotate(90 * (turned - 2), seen.centerX(), seen.centerY());
        } else if (turned == 2) {
            matrix.postRotate(180, p.width / 2f, p.height / 2f);
        }
        view.setTransform(matrix);
    }

    // ---- Life ---------------------------------------------------------------------------------

    private boolean allowed(String permission) {
        return checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED;
    }

    @Override protected void onStart() {
        super.onStart();
        started = true;
        orientation.enable();
        start();
    }

    @Override protected void onStop() {
        started = false;
        orientation.disable();
        camera.close();
        super.onStop();
    }

    private void start() {
        if (!started || finished) return;
        if (!allowed(Manifest.permission.CAMERA)) {
            if (asked) {
                message.setText("Mumina may not use the camera. You can allow it in Android's settings, under Apps.");
            } else {
                asked = true;
                requestPermissions(new String[]{Manifest.permission.CAMERA}, PERMISSIONS);
            }
            return;
        }
        message.setText("");
        if (view.isAvailable()) camera.open(view.getSurfaceTexture());
    }

    @Override public void onRequestPermissionsResult(int request, String[] names, int[] granted) {
        List<String> all = new ArrayList<>(java.util.Arrays.asList(names));
        if (all.contains(Manifest.permission.CAMERA)) start();
    }

    @Override public void onSurfaceTextureAvailable(SurfaceTexture texture, int w, int h) { start(); }
    @Override public void onSurfaceTextureSizeChanged(SurfaceTexture texture, int w, int h) { }
    @Override public void onSurfaceTextureUpdated(SurfaceTexture texture) { }
    @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture texture) {
        camera.close();
        return true;
    }

    // ---- Shooting -----------------------------------------------------------------------------

    private void shoot() {
        shutter.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        if (!camera.isOpen()) {
            // It was lost to another app, say.
            start();
        } else if (!camera.isVideo()) {
            camera.takePhoto(held);
        } else if (camera.isRecording()) {
            camera.stopRecording();
        } else {
            camera.startRecording(held, allowed(Manifest.permission.RECORD_AUDIO));
        }
    }

    private void nextFlash() {
        int next = (camera.flash() + 1) % 3;
        if (camera.isVideo() && next == CameraShooter.FLASH_AUTO) next = CameraShooter.FLASH_ON;
        camera.setFlash(next);
        refresh();
    }

    private void tick() {
        if (!camera.isRecording()) return;
        long s = camera.recordedMs() / 1000;
        clock.setText(String.format(Locale.ROOT, "● %d:%02d", s / 60, s % 60));
        clock.postDelayed(this::tick, 250);
    }

    @Override public void onReady() {
        place();
        refresh();
        if (camera.isVideo() && !allowed(Manifest.permission.RECORD_AUDIO)) clock.setText("Without sound");
    }

    @Override public void onRecording(boolean on) {
        refresh();
        tick();
    }

    @Override public void onSaved(File file) {
        if (finished) return;
        finished = true;
        setResult(RESULT_OK, new Intent().putExtra(PATH, file.getAbsolutePath()));
        finish();
    }

    @Override public void onTrouble(String text, boolean fatal) {
        refresh();
        message.setText(text);
        if (!fatal) message.postDelayed(() -> {
            if (text.contentEquals(message.getText())) message.setText("");
        }, 2500);
    }

    /** Leaving a recording keeps it: throwing it away by accident would be worse. */
    private void leave() {
        if (camera.isRecording()) camera.stopRecording();
        else finish();
    }

    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() { leave(); }

    @Override public boolean onKeyDown(int key, KeyEvent e) {
        boolean button = key == KeyEvent.KEYCODE_VOLUME_DOWN || key == KeyEvent.KEYCODE_VOLUME_UP
                || key == KeyEvent.KEYCODE_CAMERA;
        if (!button) return super.onKeyDown(key, e);
        if (e.getRepeatCount() == 0) shoot();
        return true;
    }
}
