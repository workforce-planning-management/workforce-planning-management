// The app's one window: connect, sign in, then my time off (spec/mobile-apps.md). Light or dark follows the system
// through Lily's two gated themes (WPM-R284), and personal screens are hidden from the app switcher (WPM-D227).
import LilyThemes
import SwiftUI
import WPMCore
#if canImport(UIKit)
import UIKit
#endif

public struct RootView: View {
    @State private var session: Session
    @Environment(\.colorScheme) private var colorScheme

    public init(session: Session) {
        _session = State(initialValue: session)
    }

    public var body: some View {
        NavigationStack {
            switch session.phase {
            case .misconfigured: MisconfiguredView(problem: session.managedProblem)
            case .needsConnection: ConnectView(session: session)
            case .signedOut: SignInView(session: session)
            case .signedIn: TimeOffView(session: session)
            }
        }
        .lilyTheme(colorScheme == .dark ? .dark : .light)
        // Record text cannot be copied out of the app (WPM-R286): no text on any screen is selectable.
        .textSelection(.disabled)
        .privacyShield()
    }
}

/// Covers the window whenever the scene is not active, so the app switcher's snapshot shows no personal data, and while the
/// screen is being recorded or mirrored (WPM-R286). A screenshot cannot be stopped on iOS and nothing here claims to.
struct PrivacyShield: ViewModifier {
    @Environment(\.scenePhase) private var scenePhase
    @State private var captured = Self.screenIsCaptured()

    /// The one rule: hidden unless the scene is active and the screen is not being captured.
    static func hides(sceneActive: Bool, captured: Bool) -> Bool { !sceneActive || captured }

    static func screenIsCaptured() -> Bool {
        #if canImport(UIKit) && !os(watchOS)
        return UIScreen.main.isCaptured
        #else
        return false
        #endif
    }

    func body(content: Content) -> some View {
        content
            .overlay {
                if Self.hides(sceneActive: scenePhase == .active, captured: captured) {
                    PrivacyCover()
                }
            }
            #if canImport(UIKit) && !os(watchOS)
            // The overlay is under anything presented: a sheet or a dialog needs a window above it.
            .background(CoverWindow(covering: Self.hides(sceneActive: scenePhase == .active, captured: captured)))
            .onReceive(NotificationCenter.default.publisher(for: UIScreen.capturedDidChangeNotification)) { _ in
                captured = Self.screenIsCaptured()
            }
            #endif
    }
}

extension View {
    func privacyShield() -> some View { modifier(PrivacyShield()) }
}

/// What is shown in place of the screen while it is hidden.
struct PrivacyCover: View {
    var body: some View {
        ZStack {
            Rectangle().fill(.background)
            Text(L("app.name")).font(.title2)
        }
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }
}

#if canImport(UIKit) && !os(watchOS)
/// Holds the cover in a window of its own, above the alert level of the scene this view is in, so that it covers the sheets,
/// dialogs and alerts presented over the root view. The keyboard is put away with it: its suggestions show typed words.
struct CoverWindow: UIViewRepresentable {
    let covering: Bool

    func makeUIView(context: Context) -> CoverHost { CoverHost() }

    func updateUIView(_ host: CoverHost, context: Context) { host.covering = covering }

    static func dismantleUIView(_ host: CoverHost, coordinator: ()) { host.covering = false }

    final class CoverHost: UIView {
        private var cover: UIWindow?
        var covering = false {
            didSet { update() }
        }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            update()
        }

        private func update() {
            guard covering, let scene = window?.windowScene else {
                cover?.isHidden = true
                cover = nil
                return
            }
            guard cover == nil else { return }
            scene.windows.forEach { $0.endEditing(true) }
            let top = UIWindow(windowScene: scene)
            top.windowLevel = .alert + 1
            top.overrideUserInterfaceStyle = window?.traitCollection.userInterfaceStyle ?? .unspecified
            top.rootViewController = UIHostingController(rootView: PrivacyCover())
            top.isHidden = false
            cover = top
        }
    }
}
#endif
