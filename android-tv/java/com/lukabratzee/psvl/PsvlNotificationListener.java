package com.lukabratzee.psvl;

import android.service.notification.NotificationListenerService;

/**
 * Grants MediaSessionManager.getActiveSessions() access so PlayStation Visual Lab can display
 * live Track Title, Artist, Album, elapsed time, and Album Art from Spotify, Plex, VLC, or Kodi
 * playing in the background on the Sony Bravia TV without interrupting surround-sound output.
 */
public final class PsvlNotificationListener extends NotificationListenerService {
    private static volatile boolean sConnected = false;

    public static boolean isListenerConnected() {
        return sConnected;
    }

    @Override
    public void onListenerConnected() {
        super.onListenerConnected();
        sConnected = true;
    }

    @Override
    public void onListenerDisconnected() {
        sConnected = false;
        super.onListenerDisconnected();
    }
}
