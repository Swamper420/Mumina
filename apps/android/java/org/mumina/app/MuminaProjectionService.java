package org.mumina.app;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/** Runs only between a positive system consent result and projection teardown. */
public final class MuminaProjectionService extends Service {
    private static final String STOP = "org.mumina.app.STOP_PROJECTION";
    private static final String CHANNEL = "projection";
    private ScreenCapture owner;

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        int id = intent == null ? 0 : intent.getIntExtra("session", 0);
        ScreenCapture capture = ScreenCapture.current(id);
        if (intent != null && STOP.equals(intent.getAction())) {
            if (capture != null) capture.stop();
            if (owner == null || owner == capture) stopSelf(startId);
            return START_NOT_STICKY;
        }
        if (capture == null) {
            stopSelf(startId);
            return START_NOT_STICKY;
        }
        owner = capture;
        try {
            getSystemService(NotificationManager.class).createNotificationChannel(
                    new NotificationChannel(CHANNEL, "Screen sharing", NotificationManager.IMPORTANCE_LOW));
            Intent stop = new Intent(this, getClass()).setAction(STOP).putExtra("session", id);
            PendingIntent action = PendingIntent.getService(this, id, stop,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            Notification notification = new Notification.Builder(this, CHANNEL)
                    .setSmallIcon(android.R.drawable.ic_menu_view)
                    .setContentTitle("Mumina")
                    .setContentText("Sharing your screen")
                    .setContentIntent(MuminaActivity.openAppIntent(this))
                    .setOngoing(true)
                    .addAction(new Notification.Action.Builder(null, "Stop", action).build())
                    .build();
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(2, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
            } else {
                startForeground(2, notification);
            }
            // Android 14 checks the running service inside getMediaProjection.
            capture.authorize();
        } catch (RuntimeException e) {
            capture.fail("Cannot start screen sharing: " + e);
        }
        return START_NOT_STICKY;
    }

    @Override public void onDestroy() {
        if (owner != null) owner.stop();
        super.onDestroy();
    }
    @Override public IBinder onBind(Intent intent) { return null; }
}
