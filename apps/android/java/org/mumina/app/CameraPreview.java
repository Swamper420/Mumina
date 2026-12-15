package org.mumina.app;

import android.content.Context;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.OutputConfiguration;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.SystemClock;
import android.util.Size;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.TreeSet;

// Camera2 capture is foreground-only. JNI start/poll run on Rust workers, Camera2 callbacks
// on a dedicated looper. A stale callback can only close its own device, never another feed.
final class CameraPreview {
    private final Context context;
    private boolean foreground;
    private Feed feed;
    private boolean owned;
    private static final byte[] EMPTY = new byte[0];

    CameraPreview(Context context) { this.context = context; }

    private static final class Lens {
        final String device, physical, label;
        final Size size;
        final boolean front;
        final int orientation;

        Lens(String device, String physical, CameraCharacteristics info, Size size) {
            this.device = device;
            this.physical = physical;
            this.size = size;
            Integer facing = info.get(CameraCharacteristics.LENS_FACING);
            front = Integer.valueOf(CameraCharacteristics.LENS_FACING_FRONT).equals(facing);
            String facingName = front ? "Front" :
                    Integer.valueOf(CameraCharacteristics.LENS_FACING_BACK).equals(facing) ? "Rear" : "External";
            Integer degrees = info.get(CameraCharacteristics.SENSOR_ORIENTATION);
            orientation = degrees == null ? 0 : degrees;
            float[] lengths = info.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS);
            String focal = lengths == null || lengths.length == 0 ? "" : " · " + lengths[0] + " mm";
            label = facingName + (physical == null ? " camera " + device : " lens " + physical) + focal;
        }

        // Stable even if USB devices are unplugged or the framework reorders cameras.
        String key() { return Uri.encode(device) + (physical == null ? "" : "/" + Uri.encode(physical)); }
    }

    private static void add(Map<String,Lens> result, String device, String physical,
                            CameraCharacteristics info) {
        StreamConfigurationMap map = info.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
        Size[] sizes = map == null ? null : map.getOutputSizes(ImageFormat.YUV_420_888);
        if (sizes == null) return;
        Size best = null;
        long distance = Long.MAX_VALUE;
        for (Size size : sizes) {
            if (size.getWidth() > 4096 || size.getHeight() > 4096) continue;
            long score = Math.abs((long)size.getWidth() * size.getHeight() - 640 * 480);
            if (score < distance) {
                best = size;
                distance = score;
            }
        }
        if (best != null) {
            Lens lens = new Lens(device, physical, info, best);
            result.put(lens.key(), lens);
        }
    }

    private Map<String,Lens> lenses() {
        Map<String,Lens> result = new LinkedHashMap<>();
        CameraManager manager = context.getSystemService(CameraManager.class);
        String[] devices;
        try {
            devices = manager.getCameraIdList();
        } catch (CameraAccessException | RuntimeException e) {
            return result;
        }
        for (String id : devices) {
            try {
                CameraCharacteristics info = manager.getCameraCharacteristics(id);
                add(result, id, null, info);
                if (Build.VERSION.SDK_INT < 28) continue;
                for (String physical : new TreeSet<>(info.getPhysicalCameraIds())) {
                    if (Arrays.asList(devices).contains(physical)) continue;
                    // Android 9 can route physical outputs without exposing lens metadata.
                    CameraCharacteristics lens = info;
                    if (Build.VERSION.SDK_INT >= 29) {
                        try {
                            lens = manager.getCameraCharacteristics(physical);
                        } catch (CameraAccessException | IllegalArgumentException ignored) { }
                    }
                    add(result, id, physical, lens);
                }
            } catch (CameraAccessException | RuntimeException ignored) {
                // A disconnected or restricted camera must not hide the rest.
            }
        }
        return result;
    }

    String names() {
        StringBuilder text = new StringBuilder();
        for (Lens lens : lenses().values())
            text.append(lens.key()).append('\t').append(lens.label).append('\n');
        return text.toString();
    }

    synchronized void foreground(boolean active) {
        foreground = active;
        if (!active && feed != null) feed.close();
    }

    synchronized String start(String id, int displayDegrees) {
        if (!foreground) return "Return to Mumina to start the camera.";
        if (owned || feed != null) return "The previous camera is still closing. Try again.";
        Lens lens = lenses().get(id);
        if (lens == null) return "Camera no longer available. Tap Refresh.";
        Feed next = new Feed(lens);
        feed = next;
        try {
            next.open();
            long deadline = SystemClock.elapsedRealtime() + 6000;
            while (feed == next && next.latest == null) {
                long remaining = deadline - SystemClock.elapsedRealtime();
                if (remaining <= 0) break;
                wait(remaining);
            }
            if (feed == next && next.latest != null) {
                int angle = (lens.orientation + (lens.front ? displayDegrees : -displayDegrees) + 360) % 360;
                owned = true;
                return lens.size.getWidth() + " " + lens.size.getHeight() + " " + angle;
            }
        } catch (CameraAccessException | RuntimeException | InterruptedException ignored) {
            // Report the same actionable failure for a busy camera and an unsupported lens.
        }
        if (feed == next) next.close();
        return "Cannot start this camera. Check camera access, close other camera apps or try another lens.";
    }

    synchronized byte[] poll(int timeout) throws InterruptedException {
        if (feed != null && feed.latest == null) wait(timeout);
        if (feed == null) return null;
        byte[] frame = feed.latest;
        feed.latest = null;
        return frame == null ? EMPTY : frame;
    }

    synchronized void stop() {
        if (feed != null) feed.close();
        owned = false;
    }

    private final class Feed extends CameraDevice.StateCallback {
        final Lens lens;
        final HandlerThread thread = new HandlerThread("mumina-camera");
        Handler handler;
        ImageReader reader;
        CameraDevice device;
        byte[] latest;

        Feed(Lens lens) { this.lens = lens; }

        void open() throws CameraAccessException {
            thread.start();
            handler = new Handler(thread.getLooper());
            reader = ImageReader.newInstance(lens.size.getWidth(), lens.size.getHeight(),
                    ImageFormat.YUV_420_888, 3);
            reader.setOnImageAvailableListener(this::receive, handler);
            context.getSystemService(CameraManager.class).openCamera(lens.device, this, handler);
        }

        @Override public void onOpened(CameraDevice camera) {
            synchronized (CameraPreview.this) {
                if (feed != this) { camera.close(); return; }
                device = camera;
                try {
                    OutputConfiguration output = new OutputConfiguration(reader.getSurface());
                    if (lens.physical != null && Build.VERSION.SDK_INT >= 28)
                        output.setPhysicalCameraId(lens.physical);
                    camera.createCaptureSessionByOutputConfigurations(Collections.singletonList(output),
                            new CameraCaptureSession.StateCallback() {
                                @Override public void onConfigured(CameraCaptureSession session) {
                                    begin(session);
                                }
                                @Override public void onConfigureFailed(CameraCaptureSession session) {
                                    onDisconnected(camera);
                                }
                            }, handler);
                } catch (CameraAccessException | RuntimeException e) { close(); }
            }
        }

        void begin(CameraCaptureSession session) {
            synchronized (CameraPreview.this) {
                if (feed != this) { session.close(); return; }
                try {
                    CaptureRequest.Builder request = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                    request.addTarget(reader.getSurface());
                    session.setRepeatingRequest(request.build(), null, handler);
                } catch (CameraAccessException | RuntimeException e) { close(); }
            }
        }

        @Override public void onDisconnected(CameraDevice camera) {
            synchronized (CameraPreview.this) {
                if (feed == this) { device = camera; close(); }
                else camera.close();
            }
        }

        @Override public void onError(CameraDevice camera, int error) { onDisconnected(camera); }

        void receive(ImageReader source) {
            synchronized (CameraPreview.this) {
                if (feed != this) return;
                try (Image image = source.acquireLatestImage()) {
                    if (image == null) return;
                    latest = nv21(image);
                    CameraPreview.this.notifyAll();
                } catch (RuntimeException e) { close(); }
            }
        }

        void close() {
            feed = null;
            if (device != null) device.close();
            if (reader != null) reader.close();
            thread.quitSafely();
            CameraPreview.this.notifyAll();
        }
    }

    // YUV_420_888 can be planar or interleaved with padding. Pack Y followed by VU.
    private static byte[] nv21(Image image) {
        int w = image.getWidth(), h = image.getHeight();
        byte[] bytes = new byte[w*h*3/2];
        Image.Plane[] planes = image.getPlanes();
        for (int p = 0; p < 3; p++) {
            Image.Plane plane = planes[p];
            ByteBuffer src = plane.getBuffer();
            int base = src.position(), step = plane.getPixelStride();
            int cols = p == 0 ? w : w/2, rows = p == 0 ? h : h/2;
            int dest = p == 0 ? 0 : w*h + (2-p);
            for (int y = 0; y < rows; y++) {
                int offset = base + y * plane.getRowStride();
                if (p == 0 && step == 1) {
                    src.position(offset);
                    src.get(bytes, dest, cols);
                    dest += cols;
                } else {
                    for (int x = 0; x < cols; x++) {
                        bytes[dest] = src.get(offset + x*step);
                        dest += p == 0 ? 1 : 2;
                    }
                }
            }
        }
        return bytes;
    }
}
