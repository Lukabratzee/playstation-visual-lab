package com.lukabratzee.psvl;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/**
 * Lightweight foreground service required by Android 10-14 exclusively while the user actively
 * opts into "TV Internal Audio" (AudioPlaybackCapture via MediaProjection).
 */
public final class PsvlCaptureService extends Service {
    private static final String CHANNEL_ID = "psvl_tv_capture";
    private static final int NOTIFICATION_ID = 5053;

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            NotificationChannel ch = new NotificationChannel(
                    CHANNEL_ID,
                    "PlayStation Visual Lab Audio Analysis",
                    NotificationManager.IMPORTANCE_LOW);
            ch.setSound(null, null);
            nm.createNotificationChannel(ch);
        }

        Notification notification = new Notification.Builder(this, CHANNEL_ID)
                .setContentTitle("PlayStation Visual Lab")
                .setContentText("Analysing TV audio locally for real-time visualisations")
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setOngoing(true)
                .build();

        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
        } else {
            startForeground(NOTIFICATION_ID, notification);
        }
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
