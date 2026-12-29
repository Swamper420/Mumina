package org.mumina.app;

import android.app.Activity;
import android.content.Intent;
import android.graphics.PixelFormat;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.Image;
import android.media.ImageReader;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.DisplayMetrics;
import android.view.Display;

import java.nio.ByteBuffer;

/** A single consent grant. Rust retains it from Choose through Start or Cancel.
 * The capture and audio workers only borrow their destination buffers for one JNI call. */
final class ScreenCapture {
    static final int REQUEST_PROJECTION = 4104;
    private static volatile ScreenCapture active;
    private final MuminaActivity activity;
    private final int id;
    private final Handler main = new Handler(Looper.getMainLooper());
    private Intent grant;
    private MediaProjection projection;
    private VirtualDisplay display;
    private ImageReader reader;
    private AudioRecord audio;
    private boolean answered, stopped, ready;
    private int width, height, density;
    private String failure;

    static ScreenCapture current(int id) {
        ScreenCapture capture = active;
        return capture != null && capture.id == id ? capture : null;
    }

    static void request(MuminaActivity activity, int id) {
        if (active != null) {
            activity.nativeScreenResult(id, 0, 0, "Screen capture is already in use.");
            return;
        }
        ScreenCapture capture = new ScreenCapture(activity, id);
        active = capture;
        try {
            activity.startActivityForResult(activity.getSystemService(MediaProjectionManager.class)
                    .createScreenCaptureIntent(), REQUEST_PROJECTION);
        } catch (RuntimeException e) {
            capture.fail("Cannot open screen picker: " + e);
        }
    }

    private ScreenCapture(MuminaActivity activity, int id) {
        this.activity = activity;
        this.id = id;
    }

    static void result(MuminaActivity activity, int result, Intent data) {
        ScreenCapture capture = active;
        if (capture == null || capture.activity != activity || capture.answered) return;
        if (result != Activity.RESULT_OK || data == null) {
            capture.fail("");
            return;
        }
        capture.grant = data;
        try {
            activity.startForegroundService(new Intent(activity, MuminaProjectionService.class)
                    .putExtra("session", capture.id));
        } catch (RuntimeException e) {
            capture.fail("Cannot run screen capture service: " + e);
        }
    }

    static void destroy(MuminaActivity activity) {
        ScreenCapture capture = active;
        if (capture != null && capture.activity == activity) capture.stop();
    }

    private final MediaProjection.Callback callback = new MediaProjection.Callback() {
        @Override public void onStop() { stop(); }
        @Override public void onCapturedContentResize(int w, int h) { resize(w, h); }
    };

    synchronized void authorize() {
        if (stopped || answered || grant == null) return;
        projection = activity.getSystemService(MediaProjectionManager.class)
                .getMediaProjection(Activity.RESULT_OK, grant);
        grant = null;
        if (projection == null) {
            fail("Android refused screen capture.");
            return;
        }
        projection.registerCallback(callback, main);
        Display screen = activity.getWindowManager().getDefaultDisplay();
        DisplayMetrics metrics = new DisplayMetrics();
        screen.getRealMetrics(metrics);
        density = metrics.densityDpi;
        resize(metrics.widthPixels, metrics.heightPixels);
        answered = true;
        activity.nativeScreenResult(id, (width << 16) | height, Math.round(screen.getRefreshRate()), "");
    }

    static void rotated(MuminaActivity activity) {
        ScreenCapture capture = active;
        if (capture == null || capture.activity != activity || Build.VERSION.SDK_INT >= 34) return;
        DisplayMetrics metrics = new DisplayMetrics();
        activity.getWindowManager().getDefaultDisplay().getRealMetrics(metrics);
        capture.resize(metrics.widthPixels, metrics.heightPixels);
    }

    private synchronized void resize(int w, int h) {
        if (stopped || w <= 0 || h <= 0) return;
        int size = activity.nativeScreenSize(w, h);
        int nextW = size >>> 16, nextH = size & 65535;
        if (width == nextW && height == nextH) return;
        width = nextW;
        height = nextH;
        if (display != null) {
            try {
                display.setSurface(null);
                display.resize(width, height, density);
                reader.close();
                display.setSurface(newReader().getSurface());
            } catch (RuntimeException e) {
                fail("Cannot resize screen capture: " + e);
            }
        }
    }

    private ImageReader newReader() {
        reader = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 3);
        ready = false;
        reader.setOnImageAvailableListener(source -> {
            synchronized (ScreenCapture.this) {
                if (source == reader && !stopped) {
                    ready = true;
                    ScreenCapture.this.notifyAll();
                }
            }
        }, main);
        return reader;
    }

    // Only called by the sender's capture worker, after Start. A projection
    // token creates exactly one display, including across orientation changes.
    synchronized int frame(ByteBuffer dst, int timeout) throws InterruptedException {
        if (stopped) return -1;
        if (display == null) {
            display = projection.createVirtualDisplay("Mumina", width, height, density,
                    DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, newReader().getSurface(), null, main);
            if (display == null) throw new IllegalStateException("Cannot create virtual display");
        }
        long until = SystemClock.elapsedRealtime() + timeout;
        while (!stopped && !ready) {
            long left = until - SystemClock.elapsedRealtime();
            if (left <= 0) return 0;
            wait(left);
        }
        if (stopped) return -1;
        ready = false;
        try (Image image = reader.acquireLatestImage()) {
            if (image == null) return 0;
            Image.Plane plane = image.getPlanes()[0];
            ByteBuffer src = plane.getBuffer();
            int stride = plane.getRowStride(), line = width * 4;
            if (plane.getPixelStride() != 4 || stride < line || image.getWidth() != width
                    || image.getHeight() != height || dst.remaining() < line * height) {
                throw new IllegalStateException("Unexpected screen pixel layout");
            }
            if (stride == line) {
                dst.put(src.limit(line * height));
            } else {
                for (int row = 0; row < height; row++) {
                    src.limit(row * stride + line).position(row * stride);
                    dst.put(src);
                }
            }
            return (width << 16) | height;
        }
    }

    synchronized String startSound() {
        if (Build.VERSION.SDK_INT < 29 || projection == null || stopped) return "Device sound unavailable";
        try {
            AudioPlaybackCaptureConfiguration config = new AudioPlaybackCaptureConfiguration.Builder(projection)
                    .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                    .addMatchingUsage(AudioAttributes.USAGE_GAME)
                    .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                    .excludeUid(android.os.Process.myUid()).build();
            AudioFormat format = new AudioFormat.Builder().setSampleRate(48000)
                    .setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
                    .setEncoding(AudioFormat.ENCODING_PCM_FLOAT).build();
            int min = AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_STEREO,
                    AudioFormat.ENCODING_PCM_FLOAT);
            audio = new AudioRecord.Builder().setAudioPlaybackCaptureConfig(config)
                    .setAudioFormat(format).setBufferSizeInBytes(Math.max(32768, min)).build();
            audio.startRecording();
            if (audio.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
                throw new IllegalStateException("AudioRecord did not start");
            }
            return "";
        } catch (RuntimeException e) {
            stopSound();
            return "Android device sound unavailable: " + e;
        }
    }

    synchronized int sound(ByteBuffer dst) {
        if (audio == null || stopped) return -1;
        return audio.read(dst, dst.remaining(), AudioRecord.READ_NON_BLOCKING);
    }

    synchronized void stopSound() {
        if (audio != null) {
            audio.release();
            audio = null;
        }
    }

    synchronized void fail(String reason) {
        failure = reason;
        stop();
    }

    synchronized void stop() {
        if (stopped) return;
        stopped = true;
        if (active == this) active = null;
        notifyAll();
        stopSound();
        if (display != null) display.release();
        if (reader != null) reader.close();
        if (projection != null) {
            projection.unregisterCallback(callback);
            projection.stop();
        }
        activity.stopService(new Intent(activity, MuminaProjectionService.class));
        if (!answered) activity.nativeScreenResult(id, 0, 0, failure == null ? "" : failure);
        else activity.nativeScreenStopped(id);
    }
}
