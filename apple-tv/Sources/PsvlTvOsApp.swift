import AVFoundation
import QuartzCore
import UIKit

final class MetalHostView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }
    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }
}

final class PsvlTvOsViewController: UIViewController {
    private var metalView: MetalHostView!
    private var displayLink: CADisplayLink?
    private var engine: OpaquePointer?

    override func loadView() {
        metalView = MetalHostView(frame: UIScreen.main.bounds)
        metalView.backgroundColor = .black
        let nativeScale = max(UIScreen.main.scale, UIScreen.main.nativeScale)
        metalView.contentScaleFactor = nativeScale
        metalView.metalLayer.contentsScale = nativeScale
        metalView.metalLayer.pixelFormat = .bgra8Unorm
        metalView.metalLayer.framebufferOnly = true
        metalView.metalLayer.maximumDrawableCount = 3
        view = metalView
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        configureAmbientAudioSession()
        installSiriRemoteGestures()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        UIApplication.shared.isIdleTimerDisabled = true
        ensureEngineInitialised()
        startRenderLoop()
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        stopRenderLoop()
        UIApplication.shared.isIdleTimerDisabled = false
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let scale = metalView.contentScaleFactor
        let w = UInt32(max(1.0, (metalView.bounds.width * scale).rounded()))
        let h = UInt32(max(1.0, (metalView.bounds.height * scale).rounded()))
        metalView.metalLayer.drawableSize = CGSize(width: CGFloat(w), height: CGFloat(h))
        if let eng = engine {
            psvl_tvos_resize(eng, w, h)
        }
    }

    deinit {
        stopRenderLoop()
        if let eng = engine {
            psvl_tvos_destroy(eng)
            engine = nil
        }
    }

    // Never interrupt Apple Music, Plex, or AirPlay playing in the background on Apple TV!
    private func configureAmbientAudioSession() {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.ambient, mode: .default, options: [.mixWithOthers])
            try session.setActive(true)
        } catch {
            NSLog("PSVL tvOS: AVAudioSession ambient setup warning: \(error)")
        }
    }

    private func ensureEngineInitialised() {
        if engine != nil { return }
        let scale = metalView.contentScaleFactor
        let w = UInt32(max(1.0, (metalView.bounds.width * scale).rounded()))
        let h = UInt32(max(1.0, (metalView.bounds.height * scale).rounded()))
        metalView.metalLayer.drawableSize = CGSize(width: CGFloat(w), height: CGFloat(h))

        let supportDir = FileManager.default
            .urls(for: .applicationSupportDirectory, in: .userDomainMask)
            .first?
            .appendingPathComponent("psvl", isDirectory: true)
        if let dir = supportDir {
            try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        }
        let dirPath = supportDir?.path ?? ""

        var plexToken = ""
        var plexServers = ""
        if let plistURL = Bundle.main.url(forResource: "PlexDefaults", withExtension: "plist"),
           let dict = NSDictionary(contentsOf: plistURL) {
            plexToken = (dict["plex_token"] as? String) ?? ""
            plexServers = (dict["plex_servers"] as? String) ?? ""
        }

        let layerPtr = Unmanaged.passUnretained(metalView.metalLayer).toOpaque()
        engine = dirPath.withCString { cDir in
            plexToken.withCString { cTok in
                plexServers.withCString { cSrv in
                    psvl_tvos_create(layerPtr, w, h, cDir, cTok, cSrv)
                }
            }
        }
    }

    private func startRenderLoop() {
        if displayLink != nil { return }
        let link = CADisplayLink(target: self, selector: #selector(onVSync))
        link.preferredFramesPerSecond = 60
        link.add(to: .main, forMode: .common)
        displayLink = link
    }

    private func stopRenderLoop() {
        displayLink?.invalidate()
        displayLink = nil
    }

    @objc private func onVSync() {
        if let eng = engine {
            psvl_tvos_render_frame(eng)
        }
    }

    // Siri Remote touchpad swipes (in addition to directional clickpad presses)
    private func installSiriRemoteGestures() {
        let map: [(UISwipeGestureRecognizer.Direction, Selector)] = [
            (.left, #selector(onSwipeLeft)),
            (.right, #selector(onSwipeRight)),
            (.up, #selector(onSwipeUp)),
            (.down, #selector(onSwipeDown)),
        ]
        for (dir, sel) in map {
            let rec = UISwipeGestureRecognizer(target: self, action: sel)
            rec.direction = dir
            view.addGestureRecognizer(rec)
        }
    }

    @objc private func onSwipeLeft() { _ = dispatchAction(1) }
    @objc private func onSwipeRight() { _ = dispatchAction(2) }
    @objc private func onSwipeUp() { _ = dispatchAction(3) }
    @objc private func onSwipeDown() { _ = dispatchAction(4) }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var handled = false
        for press in presses {
            switch press.type {
            case .leftArrow:
                handled = dispatchAction(1) || handled
            case .rightArrow:
                handled = dispatchAction(2) || handled
            case .upArrow:
                handled = dispatchAction(3) || handled
            case .downArrow:
                handled = dispatchAction(4) || handled
            case .select:
                handled = dispatchAction(5) || handled
            case .menu:
                // Returns false when OSD is closed so tvOS exits cleanly to the Apple TV Home screen.
                handled = dispatchAction(6) || handled
            case .playPause:
                handled = dispatchAction(7) || handled
            default:
                break
            }
        }
        if !handled {
            super.pressesBegan(presses, with: event)
        }
    }

    private func dispatchAction(_ action: Int32) -> Bool {
        guard let eng = engine else { return false }
        return psvl_tvos_on_action(eng, action)
    }
}

@main
final class PsvlTvOsAppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        let win = UIWindow(frame: UIScreen.main.bounds)
        win.rootViewController = PsvlTvOsViewController()
        win.makeKeyAndVisible()
        self.window = win
        return true
    }
}
