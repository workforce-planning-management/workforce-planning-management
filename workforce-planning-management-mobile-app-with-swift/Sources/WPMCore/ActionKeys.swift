// One idempotency key for one action until it succeeds (WPM-R326, WPM-D272). Pure: the clock and the key maker are passed in.
import Foundation

/// The keys of writes whose outcome is not known. When an answer is lost, the same action again goes out under the same key,
/// and the service replays its first answer instead of doing it twice. Held in memory only (WPM-D227).
public struct ActionKeys: Sendable {
    /// How long after its most recent failure the same action is still taken as a retry: ten minutes.
    public static let retryWithin: TimeInterval = 10 * 60

    private var held: [APIRequest: (key: String, since: Date)] = [:]

    public init() {}

    /// The key to send `request` under: the one it was first sent under, or a new one. A changed request is another action.
    public mutating func key(for request: APIRequest, now: Date,
                             new: () -> String = { UUID().uuidString.lowercased() }) -> String {
        held = held.filter { now.timeIntervalSince($0.value.since) < Self.retryWithin }
        if let known = held[request] { return known.key }
        let key = new()
        held[request] = (key, now)
        return key
    }

    /// Start a fresh retry window when the failure reaches the caller.
    public mutating func failed(_ request: APIRequest, now: Date) {
        if let previous = held[request] { held[request] = (previous.key, now) }
    }

    /// An action succeeded. Every key is let go: after another change, the same words again may mean "do it again", and a
    /// replay would say that it was done when it was not.
    public mutating func succeeded() {
        held = [:]
    }
}
