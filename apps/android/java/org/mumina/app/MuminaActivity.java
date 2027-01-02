package org.mumina.app;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

/**
 * The Mumina activity: Slint renders into this NativeActivity from {@code libmumina_android.so}.
 * Rust calls the public methods below over JNI (see {@code apps/desktop/src/android/}) and
 * receives results through the {@code native*} methods it registers at startup.
 */
public class MuminaActivity extends NativeActivity {
    private final CameraPreview preview = new CameraPreview(this);
    private final GameTouch gameTouch = new GameTouch(this);

    @Override protected void onResume() {
        super.onResume();
        preview.foreground(true);
    }

    // Visible or not decides about decoding, not focus: dialogs and split screen only pause.
    @Override protected void onStart() {
        super.onStart();
        reportVisible(true);
    }

    @Override protected void onStop() {
        reportVisible(false);
        super.onStop();
    }

    private void reportVisible(boolean visible) {
        try {
            nativeVisible(visible);
        } catch (UnsatisfiedLinkError ignored) {
            // Natives not registered yet: the app starts visible.
        }
    }

    @Override protected void onPause() {
        preview.foreground(false);
        super.onPause();
    }

    public String cameraNames() { return preview.names(); }

    public String startCamera(String id) {
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            runOnUiThread(() -> requestPermissions(new String[]{Manifest.permission.CAMERA}, 4103));
            return "Allow camera access, then tap Start Camera again. You can also allow it in Android Settings.";
        }
        return preview.start(id);
    }

    /** Clockwise display rotation in degrees, read per frame so shares follow the phone. */
    public int cameraRotation() { return getWindowManager().getDefaultDisplay().getRotation() * 90; }
    public byte[] cameraFrame(int slot, int timeout) throws InterruptedException {
        return preview.poll(slot, timeout);
    }
    public void stopCamera() { preview.stop(); }

    /** The phone's H.264 codecs with their limits for one size, see {@link AvcCodecs}. */
    public String avcCodecs(boolean encoders, int width, int height) {
        return AvcCodecs.list(encoders, width, height);
    }

    private static final int REQUEST_PICK = 4101;
    private static final int REQUEST_PERMISSIONS = 4102;
    // 4104 is ScreenCapture.REQUEST_PROJECTION.
    private static final int REQUEST_CAMERA = 4105;
    private static final long MAX_COPY_BYTES = 512L * 1024 * 1024;
    private static final String MESSAGES_CHANNEL = "messages";

    private final List<String[]> pendingIntents = new ArrayList<>();
    private volatile boolean nativeReady;
    private int nextNotificationId = 100;

    native void nativeFilesPicked(String[] paths);

    native void nativeFocusChanged(boolean focused);

    native void nativeIntent(String kind, String value);

    native void nativeBack();

    native void nativeVisible(boolean visible);
    native void nativeGameTouch(int finger, int kind, float x, float y);
    native void nativeScreenResult(int id, int size, int hz, String error);
    native void nativeScreenStopped(int id);
    native int nativeScreenSize(int width, int height);

    public int screenApi() { return android.os.Build.VERSION.SDK_INT; }

    public void requestScreenCapture(int id) {
        runOnUiThread(() -> ScreenCapture.request(this, id));
    }

    public void stopScreenCapture(int id) {
        runOnUiThread(() -> {
            ScreenCapture capture = ScreenCapture.current(id);
            if (capture != null) capture.stop();
        });
    }

    public int screenFrame(int id, java.nio.ByteBuffer dst, int timeout) throws InterruptedException {
        ScreenCapture capture = ScreenCapture.current(id);
        return capture == null ? -1 : capture.frame(dst, timeout);
    }

    public String startScreenSound(int id) {
        ScreenCapture capture = ScreenCapture.current(id);
        return capture == null ? "Choose your phone screen first." : capture.startSound();
    }

    public int screenSound(int id, java.nio.ByteBuffer dst) {
        ScreenCapture capture = ScreenCapture.current(id);
        return capture == null ? -1 : capture.sound(dst);
    }

    public void stopScreenSound(int id) {
        ScreenCapture capture = ScreenCapture.current(id);
        if (capture != null) capture.stopSound();
    }

    @Override public void onConfigurationChanged(android.content.res.Configuration config) {
        super.onConfigurationChanged(config);
        ScreenCapture.rotated(this);
    }

    @Override protected void onDestroy() {
        gameTouch.set(false);
        ScreenCapture.destroy(this);
        super.onDestroy();
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        deleteRecursively(new File(getCacheDir(), "picked"));
        // Not when Android brings the app back from behind its own camera.
        if (savedInstanceState == null) deleteRecursively(CameraActivity.folder(this));
        handleIntent(getIntent());
        // Back goes to the UI whatever has focus. Slint's own callback (default priority)
        // finishes the activity when no focused element takes the key, which would drop the
        // window while the voice service keeps running.
        if (Build.VERSION.SDK_INT >= 33) {
            OnBackInvokedCallback back = this::back;
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_OVERLAY, back);
        }
    }

    /** Back keys Slint did not handle (and Android 12 and older). */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        back();
    }

    private void back() {
        if (!nativeReady) {
            moveTaskToBack(true);
            return;
        }
        try {
            nativeBack();
        } catch (UnsatisfiedLinkError e) {
            moveTaskToBack(true);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIntent(intent);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (nativeReady) {
            try {
                nativeFocusChanged(hasFocus);
            } catch (UnsatisfiedLinkError ignored) {
                // Natives not registered yet.
            }
        }
    }

    // ---- Called from Rust ----------------------------------------------------------------

    /** The UI is up: deliver invite links and shared files received so far. */
    public void nativeReady() {
        List<String[]> queued;
        synchronized (pendingIntents) {
            nativeReady = true;
            queued = new ArrayList<>(pendingIntents);
            pendingIntents.clear();
        }
        for (String[] item : queued) {
            nativeIntent(item[0], item[1]);
        }
    }

    /**
     * A video fills the screen: keep it on and without the status and navigation bars (a swipe
     * shows them for a moment). A wide video is held sideways, whichever way the phone is turned
     * and also with the rotation locked, which only the sensor orientations ignore.
     */
    @SuppressWarnings("deprecation")
    public void setFullView(boolean on, boolean landscape) {
        runOnUiThread(() -> {
            setRequestedOrientation(on && landscape
                    ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                    : ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
            if (on) {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            } else {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController c = getWindow().getInsetsController();
                if (c == null) {
                    return;
                }
                if (on) {
                    c.setSystemBarsBehavior(
                            WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                    c.hide(WindowInsets.Type.systemBars());
                } else {
                    c.show(WindowInsets.Type.systemBars());
                }
            } else {
                View decor = getWindow().getDecorView();
                decor.setSystemUiVisibility(on
                        ? View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        : 0);
            }
        });
    }

    /** A game of the arcade takes all touches, see {@link GameTouch}. */
    public void catchTouches(boolean on) { runOnUiThread(() -> gameTouch.set(on)); }

    /** Add a game's picture to the gallery, in Pictures/Mumina. Any thread but the main one. */
    public boolean savePicture(String name, byte[] png) {
        ContentValues picture = new ContentValues();
        picture.put(MediaStore.Images.Media.DISPLAY_NAME, name + ".png");
        picture.put(MediaStore.Images.Media.MIME_TYPE, "image/png");
        if (Build.VERSION.SDK_INT >= 29) {
            picture.put(MediaStore.Images.Media.RELATIVE_PATH,
                    Environment.DIRECTORY_PICTURES + "/Mumina");
        }
        ContentResolver resolver = getContentResolver();
        Uri uri = null;
        try {
            uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, picture);
            if (uri == null) return false;
            try (OutputStream out = resolver.openOutputStream(uri)) {
                out.write(png);
            }
            return true;
        } catch (IOException | RuntimeException e) {
            Log.w("Mumina", "cannot save a picture", e);
            if (uri != null) resolver.delete(uri, null, null);
            return false;
        }
    }

    /** Ask for the microphone (voice), notifications (Android 13+) and legacy storage access. */
    public void requestStartupPermissions() {
        runOnUiThread(() -> {
            List<String> wanted = new ArrayList<>();
            wanted.add(Manifest.permission.RECORD_AUDIO);
            if (Build.VERSION.SDK_INT >= 33) {
                wanted.add(Manifest.permission.POST_NOTIFICATIONS);
            }
            if (Build.VERSION.SDK_INT <= 28) {
                wanted.add(Manifest.permission.WRITE_EXTERNAL_STORAGE);
            }
            List<String> missing = new ArrayList<>();
            for (String p : wanted) {
                if (checkSelfPermission(p) != PackageManager.PERMISSION_GRANTED) {
                    missing.add(p);
                }
            }
            if (!missing.isEmpty()) {
                requestPermissions(missing.toArray(new String[0]), REQUEST_PERMISSIONS);
            }
        });
    }

    /** Open the system document picker; the result arrives via {@link #nativeFilesPicked}. */
    public void pickFiles(boolean multiple) {
        runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
            try {
                startActivityForResult(intent, REQUEST_PICK);
            } catch (ActivityNotFoundException e) {
                nativeFilesPicked(new String[0]);
            }
        });
    }

    public boolean hasCamera() {
        return getPackageManager().hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY);
    }

    /** Open the camera; the photo or video arrives via {@link #nativeFilesPicked}. */
    public void takePicture() {
        runOnUiThread(() -> startActivityForResult(new Intent(this, CameraActivity.class), REQUEST_CAMERA));
    }

    public void openUrl(String url) {
        if (url == null) {
            return;
        }
        Uri uri = Uri.parse(url);
        String scheme = uri.getScheme();
        if (!"http".equalsIgnoreCase(scheme) && !"https".equalsIgnoreCase(scheme)) {
            return;
        }
        Intent intent = new Intent(Intent.ACTION_VIEW, uri);
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        runOnUiThread(() -> {
            try {
                startActivity(intent);
            } catch (ActivityNotFoundException ignored) {
                // No browser installed.
            }
        });
    }

    /** Open a local file with the app that handles its type (a folder: the Downloads app). */
    public void openPath(String path) {
        File file = new File(path);
        Intent intent;
        if (file.isDirectory()) {
            intent = new Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS);
        } else {
            Uri uri = MuminaFileProvider.uriFor(this, file);
            intent = new Intent(Intent.ACTION_VIEW);
            intent.setDataAndType(uri, mimeType(file.getName()));
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            intent = Intent.createChooser(intent, file.getName());
        }
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        Intent launch = intent;
        runOnUiThread(() -> {
            try {
                startActivity(launch);
            } catch (ActivityNotFoundException ignored) {
                // Nothing can open it.
            }
        });
    }

    /**
     * Open the package installer for a downloaded, signature-verified update. Without the
     * "install unknown apps" permission, open its settings page first (then tap Update again).
     */
    public void installApk(String path) {
        Intent intent;
        if (!getPackageManager().canRequestPackageInstalls()) {
            intent = new Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + getPackageName()));
        } else {
            intent = new Intent(Intent.ACTION_VIEW);
            intent.setDataAndType(MuminaFileProvider.uriFor(this, new File(path)),
                    "application/vnd.android.package-archive");
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        }
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        Intent launch = intent;
        runOnUiThread(() -> {
            try {
                startActivity(launch);
            } catch (ActivityNotFoundException ignored) {
                // No installer: the update stays in the cache.
            }
        });
    }

    /** A chat message notification; tapping it brings the app back. */
    public void notifyMessage(String title, String body) {
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED) {
            return;
        }
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm == null) {
            return;
        }
        NotificationChannel channel = new NotificationChannel(
                MESSAGES_CHANNEL, "Messages", NotificationManager.IMPORTANCE_HIGH);
        nm.createNotificationChannel(channel);
        Notification n = new Notification.Builder(this, MESSAGES_CHANNEL)
                .setSmallIcon(R.drawable.ic_chat)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setCategory(Notification.CATEGORY_MESSAGE)
                .setAutoCancel(true)
                .setContentIntent(openAppIntent(this))
                .build();
        int id;
        synchronized (this) {
            id = nextNotificationId++;
        }
        nm.notify(id, n);
    }

    public void moveToBackground() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    /** Start or stop the foreground service that keeps voice running in the background. */
    public void setVoiceActive(boolean active, String label) {
        Intent intent = new Intent(this, MuminaVoiceService.class);
        if (active) {
            intent.putExtra(MuminaVoiceService.EXTRA_LABEL, label);
            try {
                startForegroundService(intent);
            } catch (RuntimeException e) {
                // Background start restrictions: retried on the next state change.
            }
        } else {
            stopService(intent);
        }
    }

    /** A public shared-storage directory such as {@code Download} or {@code Pictures}. */
    public String publicDir(String kind) {
        File dir = Environment.getExternalStoragePublicDirectory(kind);
        return dir == null ? null : dir.getAbsolutePath();
    }

    /**
     * Copy the bundled resources ({@code assets/models/*}) to private storage once per install
     * or update, and return that directory.
     */
    public String resourcesDir() {
        File root = new File(getFilesDir(), "resources");
        File stamp = new File(root, ".installed");
        String version;
        try {
            version = String.valueOf(
                    getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime);
        } catch (PackageManager.NameNotFoundException e) {
            version = "unknown";
        }
        if (version.equals(readSmall(stamp))) {
            return root.getAbsolutePath();
        }
        deleteRecursively(root);
        AssetManager assets = getAssets();
        try {
            String[] models = assets.list("models");
            if (models != null) {
                File dir = new File(root, "models");
                dir.mkdirs();
                for (String name : models) {
                    try (InputStream in = assets.open("models/" + name);
                            OutputStream out = new FileOutputStream(new File(dir, name))) {
                        copy(in, out);
                    }
                }
            }
            writeSmall(stamp, version);
        } catch (IOException e) {
            // Missing assets: noise cancellation falls back to a verified download.
        }
        return root.getAbsolutePath();
    }

    // ---- Activity results and incoming intents -------------------------------------------

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == ScreenCapture.REQUEST_PROJECTION) {
            ScreenCapture.result(this, resultCode, data);
            return;
        }
        if (requestCode == REQUEST_CAMERA) {
            String path = resultCode == RESULT_OK && data != null
                    ? data.getStringExtra(CameraActivity.PATH) : null;
            if (nativeReady) {
                nativeFilesPicked(path == null ? new String[0] : new String[]{path});
            } else if (path != null) {
                deliver("file", path);
            }
            return;
        }
        if (requestCode != REQUEST_PICK) {
            return;
        }
        List<Uri> uris = new ArrayList<>();
        if (resultCode == RESULT_OK && data != null) {
            ClipData clip = data.getClipData();
            if (clip != null) {
                for (int i = 0; i < clip.getItemCount(); i++) {
                    uris.add(clip.getItemAt(i).getUri());
                }
            } else if (data.getData() != null) {
                uris.add(data.getData());
            }
        }
        // Copying can take a while for large videos: off the UI thread.
        new Thread(() -> nativeFilesPicked(copyToCache(uris)), "mumina-pick").start();
    }

    private void handleIntent(Intent intent) {
        if (intent == null || intent.getAction() == null) {
            return;
        }
        String action = intent.getAction();
        if (Intent.ACTION_VIEW.equals(action) && intent.getData() != null
                && "mumina".equalsIgnoreCase(intent.getData().getScheme())) {
            deliver("link", intent.getData().toString());
        } else if (Intent.ACTION_SEND.equals(action)) {
            Uri stream = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            String text = intent.getStringExtra(Intent.EXTRA_TEXT);
            if (stream != null) {
                if (!isAllowedUri(stream)) {
                    return;
                }
                List<Uri> one = new ArrayList<>();
                one.add(stream);
                new Thread(() -> {
                    for (String path : copyToCache(one)) {
                        deliver("file", path);
                    }
                }, "mumina-share").start();
            } else if (text != null) {
                deliver("text", text);
            }
        }
    }

    private void deliver(String kind, String value) {
        synchronized (pendingIntents) {
            if (!nativeReady) {
                pendingIntents.add(new String[] {kind, value});
                return;
            }
        }
        nativeIntent(kind, value);
    }

    private boolean isAllowedUri(Uri uri) {
        if (uri == null) {
            return false;
        }
        String scheme = uri.getScheme();
        if ("file".equalsIgnoreCase(scheme)) {
            return false;
        }
        if ("content".equalsIgnoreCase(scheme)) {
            String ownAuthority = getPackageName() + ".files";
            if (ownAuthority.equalsIgnoreCase(uri.getAuthority())) {
                return false;
            }
        }
        String path = uri.getPath();
        return path == null || !isInsideAppDir(path);
    }

    private boolean isInsideAppDir(String path) {
        try {
            String canonical = new File(path).getCanonicalPath();
            File[] privateDirs = {
                getDataDir(),
                getFilesDir(),
                getCacheDir(),
            };
            for (File dir : privateDirs) {
                if (dir == null) {
                    continue;
                }
                String root = dir.getCanonicalPath();
                if (canonical.equals(root) || canonical.startsWith(root + File.separator)) {
                    return true;
                }
            }
        } catch (IOException ignored) {
            // Virtual content:// paths may not map to filesystem entries.
        }
        return false;
    }

    private String[] copyToCache(List<Uri> uris) {
        List<String> paths = new ArrayList<>();
        File dir = new File(new File(getCacheDir(), "picked"), String.valueOf(System.nanoTime()));
        dir.mkdirs();
        for (Uri uri : uris) {
            if (!isAllowedUri(uri)) {
                continue;
            }
            String name = displayName(uri);
            File out = uniqueFile(dir, name);
            try (InputStream in = getContentResolver().openInputStream(uri);
                    OutputStream os = new FileOutputStream(out)) {
                if (in == null) {
                    continue;
                }
                copy(in, os);
                paths.add(out.getAbsolutePath());
            } catch (IOException | SecurityException e) {
                out.delete();
            }
        }
        return paths.toArray(new String[0]);
    }

    private static File uniqueFile(File dir, String name) {
        File candidate = new File(dir, name);
        if (!candidate.exists()) {
            return candidate;
        }
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        String ext = dot > 0 ? name.substring(dot) : "";
        for (int i = 1; ; i++) {
            candidate = new File(dir, stem + " (" + i + ")" + ext);
            if (!candidate.exists()) {
                return candidate;
            }
        }
    }

    private String displayName(Uri uri) {
        String name = null;
        try (Cursor c = getContentResolver().query(
                uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                name = c.getString(0);
            }
        } catch (RuntimeException ignored) {
            // Fall back to the last path segment.
        }
        if (name == null) {
            name = uri.getLastPathSegment();
        }
        if (name == null || name.isEmpty()) {
            return "file";
        }
        StringBuilder clean = new StringBuilder(name.length());
        for (int i = 0; i < name.length(); i++) {
            char ch = name.charAt(i);
            if (ch == '/' || ch == '\\' || ch < 0x20 || ch == 0x7F) {
                clean.append('_');
            } else {
                clean.append(ch);
            }
        }
        String result = clean.toString();
        if (result.isEmpty() || ".".equals(result) || "..".equals(result)) {
            return "file";
        }
        return result;
    }

    // ---- Helpers ---------------------------------------------------------------------------

    static PendingIntent openAppIntent(android.content.Context context) {
        Intent open = new Intent(context, MuminaActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
        return PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE);
    }

    static String mimeType(String name) {
        int dot = name.lastIndexOf('.');
        String ext = dot >= 0 ? name.substring(dot + 1).toLowerCase(java.util.Locale.ROOT) : "";
        String mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return mime != null ? mime : "application/octet-stream";
    }

    private static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] buf = new byte[64 * 1024];
        long total = 0;
        int n;
        while ((n = in.read(buf)) > 0) {
            total += n;
            if (total > MAX_COPY_BYTES) {
                throw new IOException("file exceeds maximum copy size");
            }
            out.write(buf, 0, n);
        }
    }

    private static String readSmall(File f) {
        try (InputStream in = new java.io.FileInputStream(f)) {
            byte[] buf = new byte[64];
            int n = in.read(buf);
            return n > 0 ? new String(buf, 0, n, "UTF-8") : "";
        } catch (IOException e) {
            return "";
        }
    }

    private static void writeSmall(File f, String s) throws IOException {
        try (OutputStream out = new FileOutputStream(f)) {
            out.write(s.getBytes("UTF-8"));
        }
    }

    private static void deleteRecursively(File f) {
        File[] children = f.listFiles();
        if (children != null) {
            for (File c : children) {
                deleteRecursively(c);
            }
        }
        f.delete();
    }
}
