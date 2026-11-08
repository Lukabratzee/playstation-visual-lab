// psvl-audio-tap-spike: feasibility spike for macOS system-audio capture with a
// Core Audio process tap (macOS 14.2+). ADR-002 / docs/FIRST_WORK_SESSION.md.
//
// What it does: creates a *global* stereo process tap (every process's output,
// mixed down), wraps it in a private aggregate device, runs an IO block for N
// seconds and reports what arrived: sample format, callback rate, level and
// timestamp continuity. It records nothing to disk and plays nothing. All Core
// Audio objects are torn down on exit and on Ctrl-C.
//
// Mute behaviour is `.unmuted`: tapped apps keep playing through the speakers
// exactly as before (the visualiser must never echo or steal system audio).
//
// The first run triggers macOS's "System Audio Recording" consent prompt, so
// this is only ever started by the user, via build-and-run.sh. It has been
// compiled but NOT run by the author of this file (see docs/STATUS.md).
//
// Exit codes: 0 audio observed | 1 API error | 3 buffers arrived but all silent
//             | 4 no buffers arrived at all.

import AudioToolbox
import CoreAudio
import Foundation

// MARK: - Helpers

struct SpikeError: Error, CustomStringConvertible {
    let description: String
    init(_ what: String, status: OSStatus? = nil) {
        if let status {
            description = "\(what) failed: OSStatus \(status) (\(fourCC(status)))"
        } else {
            description = what
        }
    }
}

func fourCC(_ status: OSStatus) -> String {
    let n = UInt32(bitPattern: status)
    let bytes = [UInt8((n >> 24) & 0xFF), UInt8((n >> 16) & 0xFF), UInt8((n >> 8) & 0xFF), UInt8(n & 0xFF)]
    if bytes.allSatisfy({ $0 >= 32 && $0 < 127 }) { return "'" + String(decoding: bytes, as: UTF8.self) + "'" }
    return "0x" + String(n, radix: 16)
}

func check(_ status: OSStatus, _ what: String) throws {
    if status != noErr { throw SpikeError(what, status: status) }
}

func address(_ selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
}

func defaultOutputDevice() throws -> AudioObjectID {
    var id = AudioObjectID(kAudioObjectUnknown)
    var size = UInt32(MemoryLayout<AudioObjectID>.size)
    var addr = address(kAudioHardwarePropertyDefaultSystemOutputDevice)
    try check(AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &id), "default output device")
    guard id != kAudioObjectUnknown else { throw SpikeError("no default output device") }
    return id
}

func stringProperty(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector) throws -> String {
    var addr = address(selector)
    var value: Unmanaged<CFString>?
    var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
    try check(AudioObjectGetPropertyData(object, &addr, 0, nil, &size, &value), "read string property")
    guard let text = value?.takeRetainedValue() else { throw SpikeError("empty string property") }
    return text as String
}

func dBFS(_ linear: Double) -> String {
    linear <= 1e-9 ? "-inf" : String(format: "%.1f", 20 * log10(linear))
}

// MARK: - Meter (spike only)

/// Collects what the IO block sees. It takes a lock on the audio thread, which
/// a production adapter must not do (that one needs a lock-free ring buffer);
/// for a measurement spike the simplicity is worth it.
final class Meter {
    private let lock = NSLock()
    private var expectedSampleTime: Float64?
    private(set) var callbacks = 0
    private(set) var frames = 0
    private(set) var silentCallbacks = 0
    private(set) var discontinuities = 0
    private(set) var totalPeak: Float = 0
    // Per-report window
    private var windowSumSquares = 0.0, windowSamples = 0, windowCallbacks = 0, windowFrames = 0
    private var windowPeak: Float = 0

    func ingest(_ list: UnsafePointer<AudioBufferList>, _ time: UnsafePointer<AudioTimeStamp>, bytesPerFrame: UInt32) {
        var sumSquares = 0.0, samples = 0, peak: Float = 0, frameCount = 0
        for buffer in UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: list)) {
            guard let data = buffer.mData else { continue }
            let count = Int(buffer.mDataByteSize) / MemoryLayout<Float>.size
            let floats = data.assumingMemoryBound(to: Float.self)
            for i in 0..<count {
                let s = floats[i]
                sumSquares += Double(s * s)
                peak = max(peak, abs(s))
            }
            samples += count
            frameCount = max(frameCount, Int(buffer.mDataByteSize) / Int(max(bytesPerFrame, 1)))
        }
        lock.lock()
        defer { lock.unlock() }
        callbacks += 1
        frames += frameCount
        if peak == 0 { silentCallbacks += 1 }
        totalPeak = max(totalPeak, peak)
        if time.pointee.mFlags.contains(.sampleTimeValid) {
            if let expected = expectedSampleTime, abs(time.pointee.mSampleTime - expected) > 0.5 { discontinuities += 1 }
            expectedSampleTime = time.pointee.mSampleTime + Float64(frameCount)
        }
        windowSumSquares += sumSquares; windowSamples += samples
        windowCallbacks += 1; windowFrames += frameCount
        windowPeak = max(windowPeak, peak)
    }

    /// Returns and clears the current reporting window.
    func takeWindow() -> (callbacks: Int, frames: Int, rms: Double, peak: Float) {
        lock.lock()
        defer { lock.unlock() }
        let rms = windowSamples > 0 ? (windowSumSquares / Double(windowSamples)).squareRoot() : 0
        let result = (windowCallbacks, windowFrames, rms, windowPeak)
        windowSumSquares = 0; windowSamples = 0; windowCallbacks = 0; windowFrames = 0; windowPeak = 0
        return result
    }

    var snapshot: (callbacks: Int, frames: Int, silentCallbacks: Int, discontinuities: Int, peak: Float) {
        lock.lock()
        defer { lock.unlock() }
        return (callbacks, frames, silentCallbacks, discontinuities, totalPeak)
    }
}

// MARK: - The spike

var stopRequested = false

func run(seconds: Double) throws -> Int32 {
    print("psvl-tap-spike: macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
    let outputDevice = try defaultOutputDevice()
    let outputUID = try stringProperty(outputDevice, kAudioDevicePropertyDeviceUID)
    let outputName = (try? stringProperty(outputDevice, kAudioObjectPropertyName)) ?? "unknown"
    print("psvl-tap-spike: default output device: \(outputName) (uid \(outputUID))")

    // 1. The tap: all processes' output, stereo mixdown, source keeps playing.
    let description = CATapDescription(stereoGlobalTapButExcludeProcesses: [])
    description.name = "PSVL tap spike"
    description.isPrivate = true
    description.muteBehavior = .unmuted
    var tapID = AudioObjectID(kAudioObjectUnknown)
    try check(AudioHardwareCreateProcessTap(description, &tapID), "AudioHardwareCreateProcessTap")
    defer { _ = AudioHardwareDestroyProcessTap(tapID) }

    // 2. What format will the tap deliver?
    var format = AudioStreamBasicDescription()
    var formatSize = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
    var formatAddress = address(kAudioTapPropertyFormat)
    try check(AudioObjectGetPropertyData(tapID, &formatAddress, 0, nil, &formatSize, &format), "read tap format")
    let isFloat32 = format.mFormatID == kAudioFormatLinearPCM
        && (format.mFormatFlags & kAudioFormatFlagIsFloat) != 0 && format.mBitsPerChannel == 32
    let interleaved = (format.mFormatFlags & kAudioFormatFlagIsNonInterleaved) == 0
    print("psvl-tap-spike: tap format: \(format.mSampleRate) Hz, \(format.mChannelsPerFrame) ch, "
        + "\(format.mBitsPerChannel)-bit \(isFloat32 ? "float" : "NOT float32"), "
        + "\(interleaved ? "interleaved" : "non-interleaved"), \(format.mBytesPerFrame) bytes/frame")
    guard isFloat32 else { throw SpikeError("tap delivers a format this spike does not decode") }

    // 3. A private aggregate device that contains the tap. The default output
    //    device is the clock master; the tap is drift-compensated against it.
    let aggregate: [String: Any] = [
        kAudioAggregateDeviceNameKey: "PSVL tap spike aggregate",
        kAudioAggregateDeviceUIDKey: UUID().uuidString,
        kAudioAggregateDeviceMainSubDeviceKey: outputUID,
        kAudioAggregateDeviceIsPrivateKey: true,
        kAudioAggregateDeviceIsStackedKey: false,
        kAudioAggregateDeviceTapAutoStartKey: true,
        kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: outputUID]],
        kAudioAggregateDeviceTapListKey: [[
            kAudioSubTapDriftCompensationKey: true,
            kAudioSubTapUIDKey: description.uuid.uuidString,
        ]],
    ]
    var aggregateID = AudioObjectID(kAudioObjectUnknown)
    try check(AudioHardwareCreateAggregateDevice(aggregate as CFDictionary, &aggregateID), "AudioHardwareCreateAggregateDevice")
    defer { _ = AudioHardwareDestroyAggregateDevice(aggregateID) }

    // 4. IO block: analysis only. Output buffers are left untouched.
    let meter = Meter()
    var procID: AudioDeviceIOProcID?
    let queue = DispatchQueue(label: "psvl.tap.io", qos: .userInteractive)
    let bytesPerFrame = format.mBytesPerFrame
    try check(
        AudioDeviceCreateIOProcIDWithBlock(&procID, aggregateID, queue) { _, inputData, inputTime, _, _ in
            meter.ingest(inputData, inputTime, bytesPerFrame: bytesPerFrame)
        },
        "AudioDeviceCreateIOProcIDWithBlock")
    defer { if let procID { _ = AudioDeviceDestroyIOProcID(aggregateID, procID) } }
    try check(AudioDeviceStart(aggregateID, procID), "AudioDeviceStart")
    defer { _ = AudioDeviceStop(aggregateID, procID) }

    print("psvl-tap-spike: capturing for \(Int(seconds)) s. Nothing is recorded or played back. Play some audio now. Ctrl-C stops early.")

    // Ctrl-C must still run the teardown above.
    signal(SIGINT, SIG_IGN)
    let interrupt = DispatchSource.makeSignalSource(signal: SIGINT, queue: .main)
    interrupt.setEventHandler { stopRequested = true }
    interrupt.resume()

    let started = Date()
    var elapsed = 0
    while !stopRequested && Date().timeIntervalSince(started) < seconds {
        RunLoop.main.run(until: Date().addingTimeInterval(1))
        elapsed += 1
        let w = meter.takeWindow()
        print(String(format: "[%3d s] callbacks=%3d frames=%6d rms=%@ dBFS peak=%@ dBFS", elapsed, w.callbacks, w.frames, dBFS(w.rms), dBFS(Double(w.peak))))
    }

    let total = meter.snapshot
    let wall = max(Date().timeIntervalSince(started), 0.001)
    print(String(format: "psvl-tap-spike: RESULT callbacks=%d frames=%d effective_rate=%.0f Hz silent_callbacks=%d discontinuities=%d peak=%@ dBFS",
                 total.callbacks, total.frames, Double(total.frames) / wall, total.silentCallbacks, total.discontinuities, dBFS(Double(total.peak))))

    if total.callbacks == 0 {
        print("psvl-tap-spike: VERDICT no buffers arrived. The tap started but the IO block never ran.")
        return 4
    }
    if total.peak == 0 {
        print("psvl-tap-spike: VERDICT only silence arrived. Either nothing was playing, or System Audio Recording permission was denied: "
            + "check System Settings > Privacy & Security > Screen & System Audio Recording > System Audio Recording Only.")
        return 3
    }
    print("psvl-tap-spike: VERDICT audio observed. Process-tap capture works on this machine for the audio that was playing.")
    return 0
}

let seconds = CommandLine.arguments.count > 1 ? (Double(CommandLine.arguments[1]) ?? 10) : 10
do {
    exit(try run(seconds: max(1, seconds)))
} catch {
    fputs("psvl-tap-spike: ERROR \(error)\n", stderr)
    fputs("psvl-tap-spike: if this is a permission error, allow System Audio Recording for this app and run again.\n", stderr)
    exit(1)
}
