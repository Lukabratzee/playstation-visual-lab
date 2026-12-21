package com.lukabratzee.psvl;

import android.Manifest;
import android.annotation.TargetApi;
import android.app.Activity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.media.AudioAttributes;
import android.media.AudioDeviceInfo;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.MediaMetadata;
import android.media.MediaRecorder;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.media.session.MediaController;
import android.media.session.MediaSessionManager;
import android.media.session.PlaybackState;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.view.Choreographer;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;

import java.util.List;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

/**
 * Sony Bravia Android TV / Google TV Leanback Host Activity.
 *
 * Crucial living-room audio guarantee:
 * This Activity NEVER requests Android audio focus and NEVER opens an audio output stream,
 * so background music and HDMI eARC / optical output to an external Sony surround-sound
 * system continue playing completely uninterrupted while visualisations run at 60 FPS.
 */
public final class PsvlTvActivity extends Activity
        implements SurfaceHolder.Callback, Choreographer.FrameCallback {

    static {
        System.loadLibrary("psvl_tv");
    }

    private static final int REQ_RECORD_AUDIO = 101;
    private static final int REQ_MEDIA_PROJECTION = 102;
    private static final int SAMPLE_RATE = 48000;

    private static final int CAPTURE_NONE = 0;
    private static final int CAPTURE_MIC = 1;
    private static final int CAPTURE_PLAYBACK = 2;

    private SurfaceView mSurfaceView;
    private WifiManager.MulticastLock mMulticastLock;
    private boolean mResumed = false;
    private boolean mHasSurface = false;
    private long mFrameTick = 0;

    private int mActiveCaptureMode = CAPTURE_NONE;
    private boolean mMicPermissionPrompted = false;
    private boolean mProjectionPromptInFlight = false;
    private MediaProjection mMediaProjection;
    private volatile boolean mAudioThreadRunning = false;
    private Thread mAudioThread;

    private String mCachedArtIdentity = "";
    private byte[] mCachedArtRgba64 = null;
    private ScheduledExecutorService mMediaPoller;
    private volatile MediaController mActiveMediaController;

    // Native Rust JNI entrypoints (crates/tv-android/src/android_jni.rs)
    private native void nativeInit(String filesDir);
    private native void nativeSetPlexConfig(String token, String serversCsv);
    private native void nativeOnSurfaceCreated(Surface surface);
    private native void nativeOnSurfaceChanged(int width, int height);
    private native void nativeOnSurfaceDestroyed();
    private native void nativeRenderFrame();
    private native boolean nativeOnKeyDown(int keyCode);
    private native int nativeGetRequestedCaptureMode();
    private native void nativeSetCaptureStatus(String label);
    private native void nativePushPcm(float[] pcm, int count, int sampleRate, String deviceLabel);
    private native void nativeUpdateNowPlaying(
            boolean hasTrack,
            String sourceApp,
            String title,
            String artist,
            String album,
            long positionMs,
            long durationMs,
            boolean isPlaying,
            byte[] artRgba64);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        applyImmersiveFullscreen();

        nativeInit(getFilesDir().getAbsolutePath());
        applyPlexIntentExtras(getIntent());

        WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
        if (wifi != null) {
            mMulticastLock = wifi.createMulticastLock("psvl_lan_sync_5053");
            mMulticastLock.setReferenceCounted(false);
        }

        mSurfaceView = new SurfaceView(this);
        mSurfaceView.setFocusable(true);
        mSurfaceView.setFocusableInTouchMode(true);
        mSurfaceView.getHolder().addCallback(this);
        setContentView(mSurfaceView);
        mSurfaceView.requestFocus();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        applyPlexIntentExtras(intent);
    }

    private void applyPlexIntentExtras(Intent intent) {
        if (intent == null) {
            return;
        }
        String token = intent.getStringExtra("plex_token");
        String servers = intent.getStringExtra("plex_servers");
        if (token != null) {
            nativeSetPlexConfig(token, (servers != null) ? servers : "");
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        mResumed = true;
        applyImmersiveFullscreen();
        if (mMulticastLock != null && !mMulticastLock.isHeld()) {
            try {
                mMulticastLock.acquire();
            } catch ( Throwable ignored ) {
            }
        }
        reconcileAudioCapture();
        startMediaPoller();
        if (mHasSurface) {
            Choreographer.getInstance().postFrameCallback(this);
        }
    }

    @Override
    protected void onPause() {
        mResumed = false;
        Choreographer.getInstance().removeFrameCallback(this);
        stopMediaPoller();
        stopAudioCaptureThread();
        mActiveCaptureMode = CAPTURE_NONE;
        if (mMulticastLock != null && mMulticastLock.isHeld()) {
            try {
                mMulticastLock.release();
            } catch ( Throwable ignored ) {
            }
        }
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        stopAudioCaptureThread();
        stopProjectionService();
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveFullscreen();
        }
    }

    @SuppressWarnings("deprecation")
    private void applyImmersiveFullscreen() {
        View decor = getWindow().getDecorView();
        decor.setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }

    // -------------------------------------------------------------------------
    // SurfaceHolder.Callback & 60 FPS Choreographer VSync Loop
    // -------------------------------------------------------------------------

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        nativeOnSurfaceCreated(holder.getSurface());
        mHasSurface = true;
        if (mResumed) {
            Choreographer.getInstance().postFrameCallback(this);
        }
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        nativeOnSurfaceChanged(width, height);
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        mHasSurface = false;
        Choreographer.getInstance().removeFrameCallback(this);
        nativeOnSurfaceDestroyed();
    }

    @Override
    public void doFrame(long frameTimeNanos) {
        if (!mResumed || !mHasSurface) {
            return;
        }
        nativeRenderFrame();
        mFrameTick++;
        if ((mFrameTick % 90L) == 0L) {
            reconcileAudioCapture();
        }
        Choreographer.getInstance().postFrameCallback(this);
    }

    // -------------------------------------------------------------------------
    // Sony Bravia TV Remote Key Handling (Volume +/- pass straight to surround!)
    // -------------------------------------------------------------------------

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (event != null && event.getRepeatCount() > 0) {
            // Prevent rapid auto-repeat from bouncing menu open/close on OK/Back/Menu buttons.
            if (keyCode == KeyEvent.KEYCODE_BACK
                    || keyCode == KeyEvent.KEYCODE_DPAD_CENTER
                    || keyCode == KeyEvent.KEYCODE_ENTER
                    || keyCode == KeyEvent.KEYCODE_MENU
                    || keyCode == KeyEvent.KEYCODE_SETTINGS) {
                return true;
            }
        }
        // Let TV remote Play/Pause, Next, and Previous buttons directly control Spotify / Plex / YouTube Music
        // playing in the background so you never have to leave PlayStation Visual Lab!
        if (handleMediaTransportKey(keyCode)) {
            return true;
        }
        if (nativeOnKeyDown(keyCode)) {
            reconcileAudioCapture();
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    private boolean handleMediaTransportKey(int keyCode) {
        MediaController mc = mActiveMediaController;
        if (mc == null) {
            return false;
        }
        try {
            MediaController.TransportControls tc = mc.getTransportControls();
            PlaybackState ps = mc.getPlaybackState();
            boolean isPlaying = (ps != null && ps.getState() == PlaybackState.STATE_PLAYING);
            switch (keyCode) {
                case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
                    if (isPlaying) {
                        tc.pause();
                    } else {
                        tc.play();
                    }
                    return true;
                case KeyEvent.KEYCODE_MEDIA_PLAY:
                    tc.play();
                    return true;
                case KeyEvent.KEYCODE_MEDIA_PAUSE:
                    tc.pause();
                    return true;
                case KeyEvent.KEYCODE_MEDIA_NEXT:
                case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD:
                    tc.skipToNext();
                    return true;
                case KeyEvent.KEYCODE_MEDIA_PREVIOUS:
                case KeyEvent.KEYCODE_MEDIA_REWIND:
                    tc.skipToPrevious();
                    return true;
                default:
                    return false;
            }
        } catch (Throwable ignored) {
            return false;
        }
    }

    private void startMediaPoller() {
        stopMediaPoller();
        mMediaPoller = Executors.newSingleThreadScheduledExecutor(r -> {
            Thread t = new Thread(r, "psvl-tv-media");
            t.setDaemon(true);
            return t;
        });
        mMediaPoller.scheduleWithFixedDelay(this::pollMediaSessions, 0, 1500, TimeUnit.MILLISECONDS);
    }

    private void stopMediaPoller() {
        ScheduledExecutorService exec = mMediaPoller;
        mMediaPoller = null;
        if (exec != null) {
            exec.shutdownNow();
        }
    }

    // -------------------------------------------------------------------------
    // Audio Capture Router (USB / TV Mic AudioRecord & Android 10+ PlaybackCapture)
    // -------------------------------------------------------------------------

    private void reconcileAudioCapture() {
        if (!mResumed) {
            return;
        }
        int desired = nativeGetRequestedCaptureMode();
        if (desired == mActiveCaptureMode) {
            return;
        }

        if (desired == CAPTURE_NONE) {
            stopAudioCaptureThread();
            mActiveCaptureMode = CAPTURE_NONE;
            nativeSetCaptureStatus("Standby");
            return;
        }

        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            nativeSetCaptureStatus("Mic permission needed");
            if (!mMicPermissionPrompted) {
                mMicPermissionPrompted = true;
                requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQ_RECORD_AUDIO);
            }
            return;
        }

        if (desired == CAPTURE_MIC) {
            stopAudioCaptureThread();
            startMicCaptureThread();
            mActiveCaptureMode = CAPTURE_MIC;
            return;
        }

        if (desired == CAPTURE_PLAYBACK) {
            if (Build.VERSION.SDK_INT < 29) {
                nativeSetCaptureStatus("Android 10+ required");
                mActiveCaptureMode = CAPTURE_PLAYBACK;
                return;
            }
            if (mMediaProjection == null) {
                if (!mProjectionPromptInFlight) {
                    mProjectionPromptInFlight = true;
                    Intent svc = new Intent(this, PsvlCaptureService.class);
                    startForegroundService(svc);
                    MediaProjectionManager mpm = getSystemService(MediaProjectionManager.class);
                    if (mpm != null) {
                        startActivityForResult(mpm.createScreenCaptureIntent(), REQ_MEDIA_PROJECTION);
                    }
                }
                return;
            }
            stopAudioCaptureThread();
            startPlaybackCaptureThreadApi29(mMediaProjection);
            mActiveCaptureMode = CAPTURE_PLAYBACK;
        }
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQ_RECORD_AUDIO) {
            reconcileAudioCapture();
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_MEDIA_PROJECTION) {
            mProjectionPromptInFlight = false;
            if (resultCode == Activity.RESULT_OK && data != null && Build.VERSION.SDK_INT >= 29) {
                MediaProjectionManager mpm = getSystemService(MediaProjectionManager.class);
                if (mpm != null) {
                    mMediaProjection = mpm.getMediaProjection(resultCode, data);
                    reconcileAudioCapture();
                    return;
                }
            }
            stopProjectionService();
            nativeSetCaptureStatus("TV capture declined (using MediaSession)");
            mActiveCaptureMode = CAPTURE_PLAYBACK;
        }
    }

    private void startMicCaptureThread() {
        AudioManager am = getSystemService(AudioManager.class);
        AudioDeviceInfo preferredUsb = null;
        AudioDeviceInfo anyInput = null;
        if (am != null) {
            AudioDeviceInfo[] inputs = am.getDevices(AudioManager.GET_DEVICES_INPUTS);
            for (AudioDeviceInfo dev : inputs) {
                int type = dev.getType();
                if (type == AudioDeviceInfo.TYPE_TELEPHONY
                        || type == AudioDeviceInfo.TYPE_REMOTE_SUBMIX
                        || type == AudioDeviceInfo.TYPE_TV_TUNER
                        || type == AudioDeviceInfo.TYPE_FM_TUNER) {
                    continue;
                }
                if (anyInput == null) {
                    anyInput = dev;
                }
                if (type == AudioDeviceInfo.TYPE_USB_DEVICE
                        || type == AudioDeviceInfo.TYPE_USB_HEADSET
                        || type == AudioDeviceInfo.TYPE_USB_ACCESSORY
                        || type == AudioDeviceInfo.TYPE_LINE_ANALOG
                        || type == AudioDeviceInfo.TYPE_WIRED_HEADSET) {
                    preferredUsb = dev;
                    break;
                }
            }
        }

        final AudioDeviceInfo chosenDevice = (preferredUsb != null) ? preferredUsb : anyInput;
        if (chosenDevice == null) {
            nativeSetCaptureStatus("No TV/USB Mic detected");
            return;
        }

        final String devName = buildDeviceLabel(chosenDevice, preferredUsb != null);
        mAudioThreadRunning = true;
        mAudioThread = new Thread(() -> {
            AudioRecord recorder = openBestMicAudioRecord(chosenDevice);
            if (recorder == null || recorder.getState() != AudioRecord.STATE_INITIALIZED) {
                nativeSetCaptureStatus("Mic unavailable");
                if (recorder != null) {
                    recorder.release();
                }
                return;
            }
            float[] floatBuf = new float[1024];
            short[] shortBuf = new short[1024];
            boolean isFloat = (recorder.getAudioFormat() == AudioFormat.ENCODING_PCM_FLOAT);
            try {
                recorder.startRecording();
                nativeSetCaptureStatus(devName);
                while (mAudioThreadRunning) {
                    if (isFloat) {
                        int n = recorder.read(floatBuf, 0, floatBuf.length, AudioRecord.READ_BLOCKING);
                        if (n > 0) {
                            nativePushPcm(floatBuf, n, recorder.getSampleRate(), devName);
                        } else if (n < 0) {
                            break;
                        }
                    } else {
                        int n = recorder.read(shortBuf, 0, shortBuf.length);
                        if (n > 0) {
                            for (int i = 0; i < n; i++) {
                                floatBuf[i] = shortBuf[i] * (1.0f / 32768.0f);
                            }
                            nativePushPcm(floatBuf, n, recorder.getSampleRate(), devName);
                        } else if (n < 0) {
                            break;
                        }
                    }
                }
            } catch (Throwable t) {
                nativeSetCaptureStatus("Mic stopped");
            } finally {
                try {
                    recorder.stop();
                } catch (Throwable ignored) {
                }
                recorder.release();
            }
        }, "psvl-tv-mic");
        mAudioThread.setDaemon(true);
        mAudioThread.start();
    }

    private AudioRecord openBestMicAudioRecord(AudioDeviceInfo preferredDevice) {
        int[] sources = new int[]{
                MediaRecorder.AudioSource.UNPROCESSED,
                MediaRecorder.AudioSource.VOICE_RECOGNITION,
                MediaRecorder.AudioSource.MIC
        };
        int[] encodings = new int[]{
                AudioFormat.ENCODING_PCM_FLOAT,
                AudioFormat.ENCODING_PCM_16BIT
        };
        int[] rates = new int[]{48000, 44100, 16000};
        for (int enc : encodings) {
            for (int rate : rates) {
                int minBytes = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, enc);
                if (minBytes <= 0) {
                    continue;
                }
                int bufferBytes = Math.max(minBytes * 2, 8192);
                for (int src : sources) {
                    try {
                        AudioRecord rec = new AudioRecord.Builder()
                                .setAudioSource(src)
                                .setAudioFormat(new AudioFormat.Builder()
                                        .setEncoding(enc)
                                        .setSampleRate(rate)
                                        .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                                        .build())
                                .setBufferSizeInBytes(bufferBytes)
                                .build();
                        if (rec.getState() == AudioRecord.STATE_INITIALIZED) {
                            if (preferredDevice != null) {
                                rec.setPreferredDevice(preferredDevice);
                            }
                            return rec;
                        }
                        rec.release();
                    } catch (Throwable ignored) {
                    }
                }
            }
        }
        return null;
    }

    @TargetApi(29)
    private void startPlaybackCaptureThreadApi29(final MediaProjection projection) {
        mAudioThreadRunning = true;
        mAudioThread = new Thread(() -> {
            AudioRecord recorder = null;
            try {
                AudioPlaybackCaptureConfiguration cfg =
                        new AudioPlaybackCaptureConfiguration.Builder(projection)
                                .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                                .addMatchingUsage(AudioAttributes.USAGE_GAME)
                                .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                                .build();
                int minBytes = AudioRecord.getMinBufferSize(
                        SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_FLOAT);
                int bufferBytes = Math.max(minBytes * 2, 8192);
                recorder = new AudioRecord.Builder()
                        .setAudioFormat(new AudioFormat.Builder()
                                .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                                .setSampleRate(SAMPLE_RATE)
                                .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                                .build())
                        .setBufferSizeInBytes(bufferBytes)
                        .setAudioPlaybackCaptureConfig(cfg)
                        .build();
                if (recorder.getState() != AudioRecord.STATE_INITIALIZED) {
                    nativeSetCaptureStatus("PlaybackCapture unavailable");
                    recorder.release();
                    return;
                }
                float[] buf = new float[1024];
                recorder.startRecording();
                nativeSetCaptureStatus("AudioPlaybackCapture");
                while (mAudioThreadRunning) {
                    int n = recorder.read(buf, 0, buf.length, AudioRecord.READ_BLOCKING);
                    if (n > 0) {
                        nativePushPcm(buf, n, SAMPLE_RATE, "AudioPlaybackCapture");
                    } else if (n < 0) {
                        break;
                    }
                }
            } catch (Throwable t) {
                nativeSetCaptureStatus("TV PCM blocked by app DRM");
            } finally {
                if (recorder != null) {
                    try {
                        recorder.stop();
                    } catch (Throwable ignored) {
                    }
                    recorder.release();
                }
            }
        }, "psvl-tv-playback");
        mAudioThread.setDaemon(true);
        mAudioThread.start();
    }

    private void stopAudioCaptureThread() {
        mAudioThreadRunning = false;
        Thread t = mAudioThread;
        mAudioThread = null;
        if (t != null) {
            try {
                t.join(250);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
    }

    private void stopProjectionService() {
        if (mMediaProjection != null) {
            try {
                mMediaProjection.stop();
            } catch (Throwable ignored) {
            }
            mMediaProjection = null;
        }
        try {
            stopService(new Intent(this, PsvlCaptureService.class));
        } catch (Throwable ignored) {
        }
    }

    private static String buildDeviceLabel(AudioDeviceInfo dev, boolean isUsb) {
        CharSequence prod = dev.getProductName();
        String name = (prod != null) ? prod.toString().trim() : "";
        String prefix = isUsb ? "USB Mic" : "TV Mic";
        if (name.isEmpty() || name.equalsIgnoreCase(Build.MODEL)) {
            return prefix;
        }
        return prefix + " (" + name + ")";
    }

    // -------------------------------------------------------------------------
    // Live Android TV MediaSession Now Playing Metadata & 64x64 Cover Art
    // -------------------------------------------------------------------------

    private void pollMediaSessions() {
        MediaSessionManager msm = getSystemService(MediaSessionManager.class);
        if (msm == null) {
            return;
        }
        List<MediaController> sessions;
        try {
            ComponentName cn = new ComponentName(this, PsvlNotificationListener.class);
            sessions = msm.getActiveSessions(cn);
        } catch (SecurityException se) {
            // NotificationListener not yet enabled via adb / TV Settings; leave LAN / audio unaffected.
            return;
        } catch (Throwable t) {
            return;
        }

        if (sessions == null || sessions.isEmpty()) {
            nativeUpdateNowPlaying(false, null, null, null, null, 0L, 0L, false, null);
            return;
        }

        MediaController chosen = null;
        for (MediaController mc : sessions) {
            if (getPackageName().equals(mc.getPackageName())) {
                continue;
            }
            PlaybackState ps = mc.getPlaybackState();
            int state = (ps != null) ? ps.getState() : PlaybackState.STATE_NONE;
            if (state == PlaybackState.STATE_PLAYING || state == PlaybackState.STATE_BUFFERING) {
                chosen = mc;
                break;
            }
            if (chosen == null && state == PlaybackState.STATE_PAUSED && mc.getMetadata() != null) {
                chosen = mc;
            }
        }
        mActiveMediaController = chosen;

        if (chosen == null) {
            nativeUpdateNowPlaying(false, null, null, null, null, 0L, 0L, false, null);
            return;
        }

        MediaMetadata meta = chosen.getMetadata();
        if (meta == null) {
            nativeUpdateNowPlaying(false, null, null, null, null, 0L, 0L, false, null);
            return;
        }

        String title = safeMetaString(meta, MediaMetadata.METADATA_KEY_TITLE);
        if (title.isEmpty()) {
            title = safeMetaString(meta, MediaMetadata.METADATA_KEY_DISPLAY_TITLE);
        }
        if (title.isEmpty()) {
            nativeUpdateNowPlaying(false, null, null, null, null, 0L, 0L, false, null);
            return;
        }

        String artist = safeMetaString(meta, MediaMetadata.METADATA_KEY_ARTIST);
        if (artist.isEmpty()) {
            artist = safeMetaString(meta, MediaMetadata.METADATA_KEY_ALBUM_ARTIST);
        }
        String album = safeMetaString(meta, MediaMetadata.METADATA_KEY_ALBUM);
        long durationMs = meta.getLong(MediaMetadata.METADATA_KEY_DURATION);

        PlaybackState ps = chosen.getPlaybackState();
        boolean isPlaying = ps != null && ps.getState() == PlaybackState.STATE_PLAYING;
        long positionMs = (ps != null) ? ps.getPosition() : 0L;

        String appName = resolveAppLabel(chosen.getPackageName());
        String artIdentity = chosen.getPackageName() + "|" + title + "|" + artist + "|" + album;
        if (!artIdentity.equals(mCachedArtIdentity)) {
            mCachedArtIdentity = artIdentity;
            Bitmap bmp = meta.getBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART);
            if (bmp == null) {
                bmp = meta.getBitmap(MediaMetadata.METADATA_KEY_ART);
            }
            if (bmp == null) {
                bmp = meta.getBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON);
            }
            mCachedArtRgba64 = bitmapToRgba64(bmp);
        }

        nativeUpdateNowPlaying(
                true,
                appName,
                title,
                artist,
                album,
                positionMs,
                durationMs,
                isPlaying,
                mCachedArtRgba64);
    }

    private static String safeMetaString(MediaMetadata meta, String key) {
        CharSequence cs = meta.getText(key);
        return (cs != null) ? cs.toString().trim() : "";
    }

    private String resolveAppLabel(String pkg) {
        if (pkg == null || pkg.isEmpty()) {
            return "Android TV";
        }
        try {
            PackageManager pm = getPackageManager();
            ApplicationInfo ai = pm.getApplicationInfo(pkg, 0);
            CharSequence label = pm.getApplicationLabel(ai);
            if (label != null && label.length() > 0) {
                return label.toString();
            }
        } catch (Throwable ignored) {
        }
        return pkg;
    }

    private static byte[] bitmapToRgba64(Bitmap src) {
        if (src == null || src.getWidth() <= 0 || src.getHeight() <= 0) {
            return null;
        }
        try {
            Bitmap scaled = Bitmap.createScaledBitmap(src, 64, 64, true);
            Bitmap argb = (scaled.getConfig() == Bitmap.Config.ARGB_8888)
                    ? scaled
                    : scaled.copy(Bitmap.Config.ARGB_8888, false);
            if (argb == null) {
                return null;
            }
            // Note: Android ARGB_8888 copyPixelsToBuffer writes R, G, B, A bytes in memory on little-endian ARM!
            // Using getPixels() makes channel order 100% endianness-independent (0xAARRGGBB -> R, G, B, A).
            int[] pixels = new int[64 * 64];
            argb.getPixels(pixels, 0, 64, 0, 0, 64, 64);
            byte[] rgba = new byte[64 * 64 * 4];
            for (int i = 0; i < pixels.length; i++) {
                int p = pixels[i];
                int o = i * 4;
                rgba[o] = (byte) ((p >> 16) & 0xFF);
                rgba[o + 1] = (byte) ((p >> 8) & 0xFF);
                rgba[o + 2] = (byte) (p & 0xFF);
                rgba[o + 3] = (byte) ((p >> 24) & 0xFF);
            }
            return rgba;
        } catch (Throwable t) {
            return null;
        }
    }
}
