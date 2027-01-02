package org.mumina.app;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.graphics.ImageFormat;
import android.graphics.Rect;
import android.graphics.SurfaceTexture;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.CaptureResult;
import android.hardware.camera2.TotalCaptureResult;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.media.MediaRecorder;
import android.os.Build;
import android.os.Handler;
import android.os.SystemClock;
import android.util.Range;
import android.util.Size;
import android.view.Surface;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/**
 * Takes photos and records videos for {@link CameraActivity}. Everything runs on the main
 * thread; Camera2 does its work on its own. Files get no location: nothing here knows it.
 */
final class CameraShooter {
    interface Listener {
        void onReady();
        void onSaved(File file);
        void onRecording(boolean on);
        void onTrouble(String message, boolean fatal);
    }

    static final int FLASH_OFF = 0, FLASH_AUTO = 1, FLASH_ON = 2;
    /** Enough for any screen, and still a file that is quick to send. */
    private static final long MOST_PIXELS = 17_000_000;
    private static final int VIDEO_FPS = 30;

    private final Activity activity;
    private final Listener listener;
    private final File folder;
    private final Handler main = new Handler(android.os.Looper.getMainLooper());

    private boolean front;
    private boolean video;
    private int flash = FLASH_OFF;
    private float zoom = 1;
    private CameraCharacteristics info;
    private Size previewSize, photoSize, videoSize;
    private SurfaceTexture texture;
    private Surface previewSurface;
    // Everything of one opened camera. Late callbacks of an older one see another number.
    private int generation;
    private CameraDevice device;
    private CameraCaptureSession session;
    private CaptureRequest.Builder preview;
    private ImageReader photos;
    private MediaRecorder recorder;
    private File recording;
    private long recordingSince;
    private boolean taking;
    /** HEVC is half as large. Not every phone encodes it, and only trying tells. */
    private boolean hevc = true;

    CameraShooter(Activity activity, File folder, Listener listener) {
        this.activity = activity;
        this.folder = folder;
        this.listener = listener;
    }

    boolean isFront() { return front; }
    boolean isVideo() { return video; }
    boolean isOpen() { return session != null; }
    boolean isRecording() { return recorder != null && recordingSince > 0; }
    long recordedMs() { return isRecording() ? SystemClock.elapsedRealtime() - recordingSince : 0; }
    Size previewSize() { return previewSize; }
    int flash() { return flash; }

    int sensorTurn() {
        Integer sensor = info == null ? null : info.get(CameraCharacteristics.SENSOR_ORIENTATION);
        return sensor == null ? 90 : sensor;
    }

    boolean hasFlash() {
        return info != null && Boolean.TRUE.equals(info.get(CameraCharacteristics.FLASH_INFO_AVAILABLE));
    }

    boolean hasOtherSide() {
        return find(!front) != null;
    }

    private CameraManager manager() { return activity.getSystemService(CameraManager.class); }

    private String find(boolean wantFront) {
        try {
            for (String id : manager().getCameraIdList()) {
                Integer facing = manager().getCameraCharacteristics(id)
                        .get(CameraCharacteristics.LENS_FACING);
                boolean isFront = facing != null && facing == CameraCharacteristics.LENS_FACING_FRONT;
                if (isFront == wantFront) return id;
            }
        } catch (CameraAccessException | RuntimeException ignored) { }
        return null;
    }

    // ---- Opening ------------------------------------------------------------------------------

    /** Open the camera chosen by side and mode. The activity has the permission by now. */
    @SuppressLint("MissingPermission")
    void open(SurfaceTexture texture) {
        close();
        this.texture = texture;
        String id = find(front);
        if (id == null) {
            front = !front;
            id = find(front);
        }
        if (id == null) {
            listener.onTrouble("This device has no camera.", true);
            return;
        }
        int mine = ++generation;
        try {
            info = manager().getCameraCharacteristics(id);
            if (!chooseSizes()) {
                listener.onTrouble("This camera can't take pictures here.", true);
                return;
            }
            manager().openCamera(id, new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice camera) {
                    if (mine != generation) { camera.close(); return; }
                    device = camera;
                    startPreview();
                }
                @Override public void onDisconnected(CameraDevice camera) {
                    camera.close();
                    if (mine == generation) lost("Another app took the camera.");
                }
                @Override public void onError(CameraDevice camera, int error) {
                    camera.close();
                    if (mine == generation) lost("The camera stopped working. Try again.");
                }
            }, main);
        } catch (CameraAccessException | RuntimeException e) {
            lost("The camera can't be opened. Close other camera apps and try again.");
        }
    }

    private void lost(String message) {
        close();
        listener.onTrouble(message, true);
    }

    void close() {
        generation++;
        // A video that was being recorded is worth keeping.
        if (isRecording()) finishRecording(false);
        dropRecorder();
        taking = false;
        session = null;
        if (device != null) device.close();
        device = null;
        if (photos != null) photos.close();
        photos = null;
        if (previewSurface != null) previewSurface.release();
        previewSurface = null;
    }

    private boolean chooseSizes() {
        StreamConfigurationMap map = info.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
        if (map == null) return false;
        photoSize = null;
        for (Size s : orEmpty(map.getOutputSizes(ImageFormat.JPEG)))
            if (area(s) <= MOST_PIXELS && (photoSize == null || area(s) > area(photoSize))) photoSize = s;
        videoSize = null;
        for (Size s : orEmpty(map.getOutputSizes(MediaRecorder.class))) {
            boolean wide = s.getWidth() * 9 == s.getHeight() * 16 && s.getHeight() <= 1080;
            if (wide && (videoSize == null || area(s) > area(videoSize))) videoSize = s;
        }
        if (videoSize == null) {
            for (Size s : orEmpty(map.getOutputSizes(MediaRecorder.class)))
                if (area(s) <= 1920 * 1080 && (videoSize == null || area(s) > area(videoSize))) videoSize = s;
        }
        Size like = video ? videoSize : photoSize;
        if (like == null) return false;
        // The same shape, so that what is seen is what is taken.
        previewSize = null;
        for (Size s : orEmpty(map.getOutputSizes(SurfaceTexture.class))) {
            double shape = (double) s.getWidth() / s.getHeight();
            boolean same = Math.abs(shape - (double) like.getWidth() / like.getHeight()) < 0.02;
            if (same && area(s) <= 1920 * 1440 && (previewSize == null || area(s) > area(previewSize))) previewSize = s;
        }
        if (previewSize == null) previewSize = like;
        return true;
    }

    private static Size[] orEmpty(Size[] sizes) { return sizes == null ? new Size[0] : sizes; }
    private static long area(Size s) { return (long) s.getWidth() * s.getHeight(); }

    private void startPreview() {
        texture.setDefaultBufferSize(previewSize.getWidth(), previewSize.getHeight());
        if (previewSurface == null) previewSurface = new Surface(texture);
        List<Surface> outputs = Collections.singletonList(previewSurface);
        if (!video) {
            if (photos == null) {
                photos = ImageReader.newInstance(photoSize.getWidth(), photoSize.getHeight(),
                        ImageFormat.JPEG, 2);
                photos.setOnImageAvailableListener(this::photoArrived, main);
            }
            outputs = Arrays.asList(previewSurface, photos.getSurface());
        }
        configure(outputs, null, () -> listener.onReady());
    }

    /** Show the camera, and send it to {@code extra} as well. */
    private void configure(List<Surface> outputs, Surface extra, Runnable then) {
        int mine = generation;
        try {
            preview = device.createCaptureRequest(
                    extra == null ? CameraDevice.TEMPLATE_PREVIEW : CameraDevice.TEMPLATE_RECORD);
            preview.addTarget(previewSurface);
            if (extra != null) preview.addTarget(extra);
            device.createCaptureSession(outputs, new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession configured) {
                    if (mine != generation) return;
                    session = configured;
                    if (repeat()) then.run();
                }
                @Override public void onConfigureFailed(CameraCaptureSession failed) {
                    if (mine == generation) lost("The camera can't be used like this.");
                }
            }, main);
        } catch (CameraAccessException | RuntimeException e) {
            lost("The camera stopped working. Try again.");
        }
    }

    private boolean repeat() {
        if (session == null) return false;
        try {
            settings(preview);
            session.setRepeatingRequest(preview.build(), null, main);
            return true;
        } catch (CameraAccessException | RuntimeException e) {
            lost("The camera stopped working. Try again.");
            return false;
        }
    }

    // ---- Settings -----------------------------------------------------------------------------

    private void settings(CaptureRequest.Builder request) {
        request.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO);
        int focus = video ? CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_VIDEO
                : CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE;
        if (contains(info.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES), focus))
            request.set(CaptureRequest.CONTROL_AF_MODE, focus);
        int exposure = CaptureRequest.CONTROL_AE_MODE_ON;
        if (!video && hasFlash() && flash != FLASH_OFF)
            exposure = flash == FLASH_ON ? CaptureRequest.CONTROL_AE_MODE_ON_ALWAYS_FLASH
                    : CaptureRequest.CONTROL_AE_MODE_ON_AUTO_FLASH;
        request.set(CaptureRequest.CONTROL_AE_MODE, exposure);
        boolean torch = video && hasFlash() && flash == FLASH_ON;
        request.set(CaptureRequest.FLASH_MODE,
                torch ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
        if (video) {
            // Dark rooms: rather a brighter picture at 15 than a black one at 30.
            Range<Integer> best = null;
            Range<Integer>[] ranges = info.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES);
            if (ranges != null) for (Range<Integer> r : ranges)
                if (r.getUpper() == VIDEO_FPS && (best == null || Math.abs(r.getLower() - 15) < Math.abs(best.getLower() - 15))) best = r;
            if (best != null) request.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, best);
        }
        applyZoom(request);
    }

    private static boolean contains(int[] all, int one) {
        if (all != null) for (int v : all) if (v == one) return true;
        return false;
    }

    private Range<Float> zoomRange() {
        if (Build.VERSION.SDK_INT >= 30) {
            Range<Float> range = info.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE);
            // Far beyond this there is only mush.
            if (range != null) return new Range<>(range.getLower(), Math.max(range.getLower(), Math.min(10f, range.getUpper())));
        }
        Float most = info.get(CameraCharacteristics.SCALER_AVAILABLE_MAX_DIGITAL_ZOOM);
        return new Range<>(1f, most == null ? 1f : Math.max(1f, Math.min(10f, most)));
    }

    private void applyZoom(CaptureRequest.Builder request) {
        zoom = zoomRange().clamp(zoom);
        if (Build.VERSION.SDK_INT >= 30 && info.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE) != null) {
            request.set(CaptureRequest.CONTROL_ZOOM_RATIO, zoom);
            return;
        }
        Rect all = info.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE);
        if (all == null) return;
        int w = Math.round(all.width() / zoom), h = Math.round(all.height() / zoom);
        int x = (all.width() - w) / 2, y = (all.height() - h) / 2;
        request.set(CaptureRequest.SCALER_CROP_REGION, new Rect(x, y, x + w, y + h));
    }

    /** Returns the zoom there is now. */
    float zoomBy(float factor) {
        if (info == null) return 1;
        zoom = zoomRange().clamp(zoom * factor);
        repeat();
        return zoom;
    }

    void setFlash(int flash) {
        this.flash = flash;
        repeat();
    }

    void setVideo(boolean video) {
        if (this.video == video || isRecording() || taking) return;
        this.video = video;
        if (video && flash == FLASH_AUTO) flash = FLASH_OFF;
        if (texture != null) open(texture);
    }

    void flip() {
        if (isRecording() || taking || texture == null) return;
        front = !front;
        zoom = 1;
        open(texture);
    }

    /** How far the result has to be turned to stand upright, for a phone held at {@code held}. */
    private int turn(int held) {
        return (sensorTurn() + (front ? -held : held) + 360) % 360;
    }

    // ---- Photos -------------------------------------------------------------------------------

    void takePhoto(int held) {
        if (video || taking || session == null) return;
        taking = true;
        if (flash == FLASH_OFF || !hasFlash()) {
            capture(held);
            return;
        }
        // Let the camera measure with its flash first, or the picture is too bright or too dark.
        int mine = generation;
        long limit = SystemClock.elapsedRealtime() + 2000;
        CameraCaptureSession.CaptureCallback measure = new CameraCaptureSession.CaptureCallback() {
            boolean started, done;
            @Override public void onCaptureCompleted(CameraCaptureSession s, CaptureRequest r, TotalCaptureResult result) {
                if (mine != generation || done) return;
                Integer state = result.get(CaptureResult.CONTROL_AE_STATE);
                boolean measuring = state != null && state == CaptureResult.CONTROL_AE_STATE_PRECAPTURE;
                started |= measuring || state == null;
                if ((started && !measuring) || SystemClock.elapsedRealtime() > limit) {
                    done = true;
                    capture(held);
                }
            }
        };
        try {
            settings(preview);
            session.setRepeatingRequest(preview.build(), measure, main);
            preview.set(CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER,
                    CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER_START);
            session.capture(preview.build(), measure, main);
            preview.set(CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER,
                    CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER_IDLE);
        } catch (CameraAccessException | RuntimeException e) {
            lost("The camera stopped working. Try again.");
        }
    }

    private void capture(int held) {
        int mine = generation;
        try {
            CaptureRequest.Builder request = device.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE);
            request.addTarget(photos.getSurface());
            settings(request);
            request.set(CaptureRequest.JPEG_ORIENTATION, turn(held));
            request.set(CaptureRequest.JPEG_QUALITY, (byte) 93);
            session.capture(request.build(), new CameraCaptureSession.CaptureCallback() {
                @Override public void onCaptureFailed(CameraCaptureSession s, CaptureRequest r,
                        android.hardware.camera2.CaptureFailure failure) {
                    if (mine != generation) return;
                    taking = false;
                    listener.onTrouble("That photo didn't work. Try again.", false);
                    repeat();
                }
            }, main);
        } catch (CameraAccessException | RuntimeException e) {
            lost("The camera stopped working. Try again.");
        }
    }

    private void photoArrived(ImageReader source) {
        byte[] jpeg;
        try (Image image = source.acquireNextImage()) {
            if (image == null) return;
            ByteBuffer buffer = image.getPlanes()[0].getBuffer();
            jpeg = new byte[buffer.remaining()];
            buffer.get(jpeg);
        } catch (RuntimeException e) {
            return;
        }
        File file = newFile("Photo", ".jpg");
        new Thread(() -> {
            boolean saved = false;
            try (FileOutputStream out = new FileOutputStream(file)) {
                out.write(jpeg);
                saved = true;
            } catch (IOException ignored) { }
            boolean ok = saved;
            main.post(() -> {
                taking = false;
                if (ok) listener.onSaved(file);
                else listener.onTrouble("There is no room for the photo.", false);
            });
        }, "mumina-photo").start();
    }

    private File newFile(String what, String extension) {
        String when = new java.text.SimpleDateFormat("yyyy-MM-dd HH.mm.ss.SSS", java.util.Locale.ROOT)
                .format(new java.util.Date());
        folder.mkdirs();
        return new File(folder, what + " " + when + extension);
    }

    // ---- Videos -------------------------------------------------------------------------------

    void startRecording(int held, boolean sound) {
        if (!video || device == null || session == null || recorder != null) return;
        hevc = hevc && prepare(held, sound, MediaRecorder.VideoEncoder.HEVC, 6_000_000);
        if (!hevc && !prepare(held, sound, MediaRecorder.VideoEncoder.H264, 10_000_000)) {
            listener.onTrouble("Videos can't be recorded right now.", false);
            return;
        }
        Surface surface = recorder.getSurface();
        configure(Arrays.asList(previewSurface, surface), surface, () -> {
            try {
                recorder.start();
                recordingSince = SystemClock.elapsedRealtime();
                listener.onRecording(true);
            } catch (RuntimeException e) {
                dropRecorder();
                if (hevc) {
                    hevc = false;
                    startRecording(held, sound);
                    return;
                }
                listener.onTrouble("Recording didn't start. Try again.", false);
                startPreview();
            }
        });
    }

    private boolean prepare(int held, boolean sound, int codec, int bitsPerSecond) {
        recording = newFile("Video", ".mp4");
        MediaRecorder next = Build.VERSION.SDK_INT >= 31 ? new MediaRecorder(activity) : new MediaRecorder();
        try {
            if (sound) next.setAudioSource(MediaRecorder.AudioSource.CAMCORDER);
            next.setVideoSource(MediaRecorder.VideoSource.SURFACE);
            next.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4);
            next.setVideoEncoder(codec);
            next.setVideoSize(videoSize.getWidth(), videoSize.getHeight());
            next.setVideoFrameRate(VIDEO_FPS);
            double share = (double) area(videoSize) / (1920 * 1080);
            next.setVideoEncodingBitRate((int) (bitsPerSecond * Math.max(0.2, share)));
            if (sound) {
                next.setAudioEncoder(MediaRecorder.AudioEncoder.AAC);
                next.setAudioChannels(1);
                next.setAudioSamplingRate(48_000);
                next.setAudioEncodingBitRate(128_000);
            }
            next.setOrientationHint(turn(held));
            next.setOutputFile(recording.getAbsolutePath());
            next.setOnErrorListener((r, what, extra) -> { if (r == recorder) stopRecording(); });
            next.prepare();
            recorder = next;
            return true;
        } catch (IOException | RuntimeException e) {
            next.release();
            recording.delete();
            return false;
        }
    }

    void stopRecording() {
        if (isRecording()) finishRecording(true);
    }

    private void finishRecording(boolean goOn) {
        File file = recording;
        boolean good = true;
        try {
            recorder.stop();
        } catch (RuntimeException e) {
            // Nothing had been written yet.
            good = false;
        }
        recording = null;
        dropRecorder();
        listener.onRecording(false);
        if (good) {
            listener.onSaved(file);
        } else {
            file.delete();
            listener.onTrouble("That was too short.", false);
            if (goOn && device != null) startPreview();
        }
    }

    private void dropRecorder() {
        recordingSince = 0;
        if (recorder != null) recorder.release();
        recorder = null;
        if (recording != null) recording.delete();
        recording = null;
    }
}
