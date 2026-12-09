// Native zero-driver macOS 14.2+ System Audio capture using Core Audio Process Tap
// (`CATapDescription` + `AudioHardwareCreateProcessTap`).
//
// Captures pure digital stereo mixdown of what the Mac is playing through its speakers
// or headphones with `.unmuted` (`CATapUnmuted`), never touching any microphone and
// never echoing or muting system playback.

#import <Foundation/Foundation.h>
#import <CoreAudio/CoreAudio.h>
#import <CoreAudio/CATapDescription.h>
#import <CoreAudio/AudioHardwareTapping.h>
#include <stdint.h>
#include <string.h>

typedef void (*psvl_tap_samples_cb)(void *user_ctx, const float *mono_samples, uint32_t count);

typedef struct PsvlMacTap {
    AudioObjectID tap_id;
    AudioObjectID agg_id;
    AudioDeviceIOProcID proc_id;
    dispatch_queue_t io_queue;
    uint32_t sample_rate;
    uint32_t channels;
    int non_interleaved;
    int started;
    psvl_tap_samples_cb callback;
    void *user_ctx;
    char device_name[256];
} PsvlMacTap;

static AudioObjectPropertyAddress make_global_addr(AudioObjectPropertySelector sel) {
    AudioObjectPropertyAddress addr;
    addr.mSelector = sel;
    addr.mScope = kAudioObjectPropertyScopeGlobal;
    addr.mElement = kAudioObjectPropertyElementMain;
    return addr;
}

static NSString *copy_string_prop(AudioObjectID obj, AudioObjectPropertySelector sel) {
    AudioObjectPropertyAddress addr = make_global_addr(sel);
    CFStringRef cf_str = NULL;
    UInt32 size = sizeof(cf_str);
    OSStatus st = AudioObjectGetPropertyData(obj, &addr, 0, NULL, &size, &cf_str);
    if (st != noErr || cf_str == NULL) {
        return nil;
    }
    return (__bridge_transfer NSString *)cf_str;
}

static void write_err(char *err_buf, uint32_t err_cap, NSString *msg) {
    if (!err_buf || err_cap == 0) return;
    const char *utf8 = msg ? [msg UTF8String] : "unknown error";
    if (!utf8) utf8 = "unknown error";
    strncpy(err_buf, utf8, err_cap - 1);
    err_buf[err_cap - 1] = '\0';
}

void psvl_macos_tap_stop(PsvlMacTap *tap) {
    if (!tap) return;
    if (tap->started && tap->agg_id != kAudioObjectUnknown && tap->proc_id != NULL) {
        AudioDeviceStop(tap->agg_id, tap->proc_id);
        tap->started = 0;
    }
    if (tap->agg_id != kAudioObjectUnknown && tap->proc_id != NULL) {
        AudioDeviceDestroyIOProcID(tap->agg_id, tap->proc_id);
        tap->proc_id = NULL;
    }
    if (tap->agg_id != kAudioObjectUnknown) {
        AudioHardwareDestroyAggregateDevice(tap->agg_id);
        tap->agg_id = kAudioObjectUnknown;
    }
    if (tap->tap_id != kAudioObjectUnknown) {
        AudioHardwareDestroyProcessTap(tap->tap_id);
        tap->tap_id = kAudioObjectUnknown;
    }
    tap->io_queue = nil;
    free(tap);
}

PsvlMacTap *psvl_macos_tap_start(
    psvl_tap_samples_cb callback,
    void *user_ctx,
    uint32_t *out_sample_rate,
    char *out_name,
    uint32_t out_name_cap,
    char *err_buf,
    uint32_t err_cap
) {
    @autoreleasepool {
        if (@available(macOS 14.2, *)) {
            AudioObjectID out_dev = kAudioObjectUnknown;
            UInt32 size = sizeof(out_dev);
            AudioObjectPropertyAddress addr = make_global_addr(kAudioHardwarePropertyDefaultSystemOutputDevice);
            OSStatus st = AudioObjectGetPropertyData(kAudioObjectSystemObject, &addr, 0, NULL, &size, &out_dev);
            if (st != noErr || out_dev == kAudioObjectUnknown) {
                write_err(err_buf, err_cap, @"no default macOS system output device");
                return NULL;
            }

            NSString *out_uid = copy_string_prop(out_dev, kAudioDevicePropertyDeviceUID);
            if (!out_uid || out_uid.length == 0) {
                write_err(err_buf, err_cap, @"failed to read default output device UID");
                return NULL;
            }
            NSString *out_dev_name = copy_string_prop(out_dev, kAudioObjectPropertyName) ?: @"System Output";

            CATapDescription *desc = [[CATapDescription alloc] initStereoGlobalTapButExcludeProcesses:@[]];
            desc.name = @"PlayStation Visual Lab System Tap";
            desc.privateTap = YES;
            desc.muteBehavior = CATapUnmuted;

            AudioObjectID tap_id = kAudioObjectUnknown;
            st = AudioHardwareCreateProcessTap(desc, &tap_id);
            if (st != noErr || tap_id == kAudioObjectUnknown) {
                write_err(
                    err_buf,
                    err_cap,
                    [NSString stringWithFormat:@"System Audio tap denied or failed (OSStatus %d) — allow System Audio Recording in System Settings > Privacy & Security", (int)st]
                );
                return NULL;
            }

            AudioStreamBasicDescription fmt;
            memset(&fmt, 0, sizeof(fmt));
            UInt32 fmt_size = sizeof(fmt);
            AudioObjectPropertyAddress fmt_addr = make_global_addr(kAudioTapPropertyFormat);
            st = AudioObjectGetPropertyData(tap_id, &fmt_addr, 0, NULL, &fmt_size, &fmt);
            if (st != noErr) {
                AudioHardwareDestroyProcessTap(tap_id);
                write_err(err_buf, err_cap, @"failed to read Core Audio tap stream format");
                return NULL;
            }

            int is_float32 = (fmt.mFormatID == kAudioFormatLinearPCM)
                && ((fmt.mFormatFlags & kAudioFormatFlagIsFloat) != 0)
                && (fmt.mBitsPerChannel == 32);
            if (!is_float32 || fmt.mSampleRate < 8000.0) {
                AudioHardwareDestroyProcessTap(tap_id);
                write_err(err_buf, err_cap, @"unexpected Core Audio tap PCM format");
                return NULL;
            }

            NSString *agg_uid = [[NSUUID UUID] UUIDString];
            NSString *tap_uid = [desc.UUID UUIDString];
            NSDictionary *agg_dict = @{
                @(kAudioAggregateDeviceNameKey): @"PSVL System Audio Aggregate",
                @(kAudioAggregateDeviceUIDKey): agg_uid,
                @(kAudioAggregateDeviceMainSubDeviceKey): out_uid,
                @(kAudioAggregateDeviceIsPrivateKey): @YES,
                @(kAudioAggregateDeviceIsStackedKey): @NO,
                @(kAudioAggregateDeviceTapAutoStartKey): @YES,
                @(kAudioAggregateDeviceSubDeviceListKey): @[
                    @{ @(kAudioSubDeviceUIDKey): out_uid }
                ],
                @(kAudioAggregateDeviceTapListKey): @[
                    @{
                        @(kAudioSubTapDriftCompensationKey): @YES,
                        @(kAudioSubTapUIDKey): tap_uid,
                    }
                ],
            };

            AudioObjectID agg_id = kAudioObjectUnknown;
            st = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)agg_dict, &agg_id);
            if (st != noErr || agg_id == kAudioObjectUnknown) {
                AudioHardwareDestroyProcessTap(tap_id);
                write_err(
                    err_buf,
                    err_cap,
                    [NSString stringWithFormat:@"AudioHardwareCreateAggregateDevice failed (OSStatus %d)", (int)st]
                );
                return NULL;
            }

            PsvlMacTap *tap = (PsvlMacTap *)calloc(1, sizeof(PsvlMacTap));
            tap->tap_id = tap_id;
            tap->agg_id = agg_id;
            tap->sample_rate = (uint32_t)(fmt.mSampleRate + 0.5);
            tap->channels = fmt.mChannelsPerFrame > 0 ? fmt.mChannelsPerFrame : 2;
            tap->non_interleaved = (fmt.mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0;
            tap->callback = callback;
            tap->user_ctx = user_ctx;
            tap->io_queue = dispatch_queue_create("com.lukabratzee.psvl.tap", DISPATCH_QUEUE_SERIAL);

            const char *dev_utf8 = [out_dev_name UTF8String];
            if (dev_utf8) {
                strncpy(tap->device_name, dev_utf8, sizeof(tap->device_name) - 1);
            }

            uint32_t ch_count = tap->channels;
            int non_inter = tap->non_interleaved;
            psvl_tap_samples_cb cb = tap->callback;
            void *ctx = tap->user_ctx;

            AudioDeviceIOProcID proc_id = NULL;
            st = AudioDeviceCreateIOProcIDWithBlock(
                &proc_id,
                agg_id,
                tap->io_queue,
                ^(
                    const AudioTimeStamp * _Nonnull inNow,
                    const AudioBufferList * _Nonnull inInputData,
                    const AudioTimeStamp * _Nonnull inInputTime,
                    AudioBufferList * _Nonnull outOutputData,
                    const AudioTimeStamp * _Nonnull inOutputTime
                ) {
                    (void)inNow;
                    (void)inInputTime;
                    (void)outOutputData;
                    (void)inOutputTime;
                    if (!inInputData || inInputData->mNumberBuffers == 0 || !cb) return;

                    float mono_stack[2048];
                    if (non_inter && inInputData->mNumberBuffers >= 1) {
                        uint32_t bufs = inInputData->mNumberBuffers;
                        uint32_t frames = inInputData->mBuffers[0].mDataByteSize / sizeof(float);
                        uint32_t offset = 0;
                        while (offset < frames) {
                            uint32_t chunk = (frames - offset) > 2048 ? 2048 : (frames - offset);
                            memset(mono_stack, 0, chunk * sizeof(float));
                            uint32_t valid_bufs = 0;
                            for (uint32_t b = 0; b < bufs; b++) {
                                const float *src = (const float *)inInputData->mBuffers[b].mData;
                                uint32_t b_frames = inInputData->mBuffers[b].mDataByteSize / sizeof(float);
                                if (!src || b_frames < offset + chunk) continue;
                                valid_bufs++;
                                for (uint32_t i = 0; i < chunk; i++) {
                                    mono_stack[i] += src[offset + i];
                                }
                            }
                            if (valid_bufs > 1) {
                                float inv = 1.0f / (float)valid_bufs;
                                for (uint32_t i = 0; i < chunk; i++) mono_stack[i] *= inv;
                            }
                            cb(ctx, mono_stack, chunk);
                            offset += chunk;
                        }
                    } else {
                        const AudioBuffer *ab = &inInputData->mBuffers[0];
                        const float *src = (const float *)ab->mData;
                        if (!src) return;
                        uint32_t ch = ab->mNumberChannels > 0 ? ab->mNumberChannels : ch_count;
                        if (ch == 0) ch = 1;
                        uint32_t total_floats = ab->mDataByteSize / sizeof(float);
                        uint32_t frames = total_floats / ch;
                        float inv = 1.0f / (float)ch;
                        uint32_t offset = 0;
                        while (offset < frames) {
                            uint32_t chunk = (frames - offset) > 2048 ? 2048 : (frames - offset);
                            for (uint32_t i = 0; i < chunk; i++) {
                                float sum = 0.0f;
                                const float *frame_ptr = src + (offset + i) * ch;
                                for (uint32_t c = 0; c < ch; c++) sum += frame_ptr[c];
                                mono_stack[i] = sum * inv;
                            }
                            cb(ctx, mono_stack, chunk);
                            offset += chunk;
                        }
                    }
                }
            );
            if (st != noErr || proc_id == NULL) {
                psvl_macos_tap_stop(tap);
                write_err(err_buf, err_cap, @"AudioDeviceCreateIOProcIDWithBlock failed");
                return NULL;
            }
            tap->proc_id = proc_id;

            st = AudioDeviceStart(agg_id, proc_id);
            if (st != noErr) {
                psvl_macos_tap_stop(tap);
                write_err(
                    err_buf,
                    err_cap,
                    [NSString stringWithFormat:@"AudioDeviceStart failed (OSStatus %d) — check System Audio Recording permission", (int)st]
                );
                return NULL;
            }
            tap->started = 1;

            if (out_sample_rate) *out_sample_rate = tap->sample_rate;
            if (out_name && out_name_cap > 0) {
                strncpy(out_name, tap->device_name, out_name_cap - 1);
                out_name[out_name_cap - 1] = '\0';
            }
            return tap;
        } else {
            write_err(err_buf, err_cap, @"macOS 14.2+ required for zero-driver System Audio capture");
            return NULL;
        }
    }
}
