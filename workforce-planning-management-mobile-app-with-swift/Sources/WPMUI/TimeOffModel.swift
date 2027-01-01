// The state behind "My time off" (spec/mobile-apps.md, WPM-R282, WPM-R283). The answer is held in memory only
// (WPM-D227). A write is sent once per tap: a second tap while one is in flight does nothing.
import Foundation
import Observation
import WPMCore

@MainActor
@Observable
public final class TimeOffModel {
    public enum State: Equatable {
        case loading
        case loaded(TimeOff)
        case failed(String)
    }

    public private(set) var state: State = .loading
    /// The year shown; `nil` until the service says which year is current.
    public private(set) var year: Int?
    public private(set) var sending = false
    /// Bumped when the scene becomes active so cancellation eligibility refreshes across UTC midnight.
    public private(set) var eligibilityEpoch = 0
    /// A cancellation that did not go through: which request, and why in the service's words. Shown on that request.
    public struct CancelProblem: Equatable {
        public let pid: String
        public let message: String
    }
    public private(set) var cancelProblem: CancelProblem?
    /// What was just done, in words, until the next action (WPM-T793).
    public private(set) var notice: String?

    @ObservationIgnored let session: Session
    @ObservationIgnored let now: @Sendable () -> Date
    /// The keys of writes whose outcome is not known (WPM-T778).
    @ObservationIgnored private var keys = ActionKeys()

    // A successful write can replace a refresh even within the same year (WPM-T850).
    @ObservationIgnored private var latestRead = 0

    public init(session: Session, now: @escaping @Sendable () -> Date = Date.init) {
        self.session = session
        self.now = now
    }

    public var today: CalendarDate { CalendarDate.utc(now()) }

    public func refreshEligibility() {
        eligibilityEpoch &+= 1
    }

    public func load() async {
        guard let client = session.client else { return }
        latestRead &+= 1
        let read = latestRead
        cancelProblem = nil
        if case .loaded = state {} else { state = .loading }
        do {
            let timeOff = try await client.timeOff(year: year)
            guard read == latestRead, session.token == client.token, session.connection == client.connection else { return }
            year = timeOff.year
            state = .loaded(timeOff)
        } catch {
            guard session.token == client.token, session.connection == client.connection else { return }
            session.handle(error)
            guard read == latestRead else { return }
            state = .failed(Words.error(error))
        }
    }

    public func show(year newYear: Int) async {
        year = newYear
        notice = nil
        state = .loading
        await load()
    }

    public func canCancel(_ request: LeaveRequest) -> Bool {
        _ = eligibilityEpoch
        return LeaveRules.canCancel(status: request.status, startOn: request.startOn, today: today)
    }

    public func cancel(_ request: LeaveRequest) async {
        guard !sending, let client = session.client, canCancel(request) else { return }
        sending = true
        defer { sending = false }
        cancelProblem = nil
        notice = nil
        let write = Endpoints.cancelLeave(client.connection, token: client.token, pid: request.pid)
        do {
            try await client.cancelLeave(pid: request.pid, key: keys.key(for: write, now: now()))
            keys.succeeded()
            notice = L("cancel.done")
            await load()
        } catch {
            keys.failed(write, now: now())
            // A late answer to a session that has ended says nothing about the one that followed it (WPM-R281).
            guard session.token == client.token, session.connection == client.connection else { return }
            session.handle(error)
            cancelProblem = CancelProblem(pid: request.pid, message: Words.error(error))
        }
    }

    /// Sends a request. Returns `nil` on success, or the problem to show.
    public func submit(_ draft: LeaveDraft) async -> String? {
        if let first = draft.problems.first { return Words.draft(first) }
        guard !sending, let client = session.client else { return nil }
        sending = true
        defer { sending = false }
        cancelProblem = nil
        notice = nil
        let write = Endpoints.requestLeave(client.connection, token: client.token, draft: draft)
        do {
            let created = try await client.requestLeave(draft, key: keys.key(for: write, now: now()))
            keys.succeeded()
            notice = created?.negativeBalance == true ? L("request.sentBelowBalance") : L("request.sent")
            // The year the leave starts in, so the request is on the screen that follows.
            year = draft.startOn.year
            await load()
            return nil
        } catch {
            keys.failed(write, now: now())
            if session.token == client.token, session.connection == client.connection { session.handle(error) }
            return Words.error(error)
        }
    }
}
