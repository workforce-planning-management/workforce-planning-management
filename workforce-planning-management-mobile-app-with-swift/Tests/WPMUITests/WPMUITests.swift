import Foundation
import SwiftUI
import Testing
@testable import WPMCore
@testable import WPMUI

private let sourcesDir = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    .appendingPathComponent("Sources/WPMUI")

private func catalog() throws -> [String: Any] {
    let data = try Data(contentsOf: sourcesDir.appendingPathComponent("Resources/Localizable.xcstrings"))
    let root = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
    return try #require(root["strings"] as? [String: Any])
}

@Suite struct StringsTests {
    /// Strings are content (WPM-R284): every key the code asks for is in the catalog with an English value.
    @Test func everyKeyInCodeIsInTheCatalog() throws {
        let strings = try catalog()
        let files = try FileManager.default.contentsOfDirectory(at: sourcesDir, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "swift" }
        let pattern = try Regex(#"L\("([A-Za-z.]+)""#)
        var used: Set<String> = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            for match in text.matches(of: pattern) {
                if let key = match.output[1].substring { used.insert(String(key)) }
            }
        }
        #expect(used.count > 50)
        for key in used { #expect(strings[key] != nil, "missing \(key)") }
        for kind in LeaveRules.kinds { #expect(strings["kind.\(kind)"] != nil, "missing kind.\(kind)") }
        for status in LeaveRules.statuses { #expect(strings["status.\(status)"] != nil, "missing status.\(status)") }
    }

    @Test func noCatalogEntryIsUnused() throws {
        let strings = try catalog()
        var text = ""
        for file in try FileManager.default.contentsOfDirectory(at: sourcesDir, includingPropertiesForKeys: nil)
        where file.pathExtension == "swift" {
            text += try String(contentsOf: file, encoding: .utf8)
        }
        for key in strings.keys where !key.hasPrefix("kind.") && !key.hasPrefix("status.") {
            #expect(text.contains("\"\(key)\""), "unused \(key)")
        }
    }

    @Test func wordsResolveFromTheBundle() {
        #expect(Words.kind("annual") == "Annual leave")
        #expect(Words.kind("sabbatical") == "sabbatical", "an unknown kind is shown as sent, never as a key")
        #expect(Words.status("approved") == "Approved")
        #expect(Words.figure(.notRecorded) == "Not recorded")
        #expect(Words.days(1) == "1 calendar day")
        #expect(Words.days(5) == "5 calendar days")
        #expect(Words.figure(.days(0)) == "0 calendar days")
        #expect(Words.absences(1, days: 3) == "1 absence, 3 calendar days")
        #expect(Words.absences(4, days: 1) == "4 absences, 1 calendar day")
    }

    @Test func errorsUseTheServicesWords() {
        #expect(Words.error(.refused(status: 422, problem: ProblemDetails(detail: "over balance"))) == "over balance")
        #expect(Words.error(.refused(status: 500, problem: nil)) == "The service refused the request.")
    }

    @Test func aYearIsSaidAsAYear() {
        #expect(Words.previousYear(2025) == "Previous year, 2025")
        #expect(Words.nextYear(2027) == "Next year, 2027")
    }

    @Test func aDateIsTheCalendarDateWithNoShift() {
        let text = Words.date(CalendarDate(iso: "2026-01-01")!)
        #expect(text.contains("2026") || text.contains("26"))
    }
}

@MainActor
@Suite struct SessionTests {
    func session(token: String? = nil, transport: any Transport = StubTransport { _ in APIResponse(status: 200, body: Data()) })
        -> (Session, InMemoryTokenStore, UserDefaults) {
        let defaults = UserDefaults(suiteName: "wpm-test-\(UUID().uuidString)")!
        let tokens = InMemoryTokenStore(token)
        return (Session(tokens: tokens, defaults: defaults, transport: transport), tokens, defaults)
    }

    @Test func connectThenSignInThenSignOut() {
        let (s, tokens, defaults) = session()
        #expect(s.phase == .needsConnection)
        #expect(s.connect("http://wpm.example.org") == .insecureScheme)
        #expect(s.phase == .needsConnection)
        #expect(s.connect("https://wpm.example.org") == nil)
        #expect(defaults.string(forKey: Session.addressKey) == "https://wpm.example.org")
        #expect(s.phase == .signedOut)
        s.signIn(token: "  v4.public.t \n")
        #expect(s.phase == .signedIn)
        #expect(tokens.read() == "v4.public.t")
        s.signOut()
        #expect(tokens.read() == nil, "sign out deletes the token")
        #expect(s.phase == .signedOut)
    }

    @Test func aTokenWithNoSavedAddressIsDeleted() {
        let (s, tokens, _) = session(token: "stale")
        #expect(s.phase == .needsConnection)
        #expect(tokens.read() == nil)
    }

    @Test func changingTheAddressDeletesTheToken() {
        let (s, tokens, _) = session()
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        s.connect("https://b.example.org")
        #expect(tokens.read() == nil)
        #expect(s.phase == .signedOut)
    }

    /// The answer to a code exchange is the token of the deployment it was asked from: after another address is connected
    /// it is dropped, and nothing carries it anywhere (WPM-R280).
    @Test func aTokenThatArrivesAfterTheAddressChangedIsDropped() async throws {
        let asked = Asked()
        let held = HeldAnswer()
        let (s, tokens, _) = session(transport: held.transport(recording: asked))
        s.connect("https://a.example.org")
        let a = try #require(s.connection)
        held.whileInFlight = {
            s.disconnect()
            s.connect("https://b.example.org")
        }
        let pkce = try PKCE(randomBytes: [UInt8](repeating: 7, count: 32))
        await SignInView(session: s).exchange(code: "c1", connection: a, configuration: s.signInConfiguration, pkce: pkce)
        #expect(s.phase == .signedOut)
        #expect(tokens.read() == nil)
        await TimeOffModel(session: s).load()
        #expect(asked.urls.map(\.host) == ["a.example.org"], "nothing was sent to the new address")
    }

    @Test func a401SignsOutAndSaysSo() {
        let (s, tokens, _) = session()
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        s.handle(.unauthorized)
        #expect(tokens.read() == nil)
        #expect(s.notice == "You have been signed out. Sign in again to continue.")
        s.signIn(token: "t2")
        s.handle(.unreachable)
        #expect(s.phase == .signedIn, "only a 401 signs out")
    }

    @Test func disconnectForgetsBoth() {
        let (s, tokens, defaults) = session()
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        s.disconnect()
        #expect(tokens.read() == nil)
        #expect(defaults.string(forKey: Session.addressKey) == nil)
        #expect(s.phase == .needsConnection)
    }

    @Test func theTimeOffModelLoadsCancelsAndSignsOutOn401() async throws {
        let calls = Counter()
        let transport = StubTransport { request in
            calls.increment()
            if request.url.path.hasSuffix("/cancel") { return APIResponse(status: 401, body: Data()) }
            return APIResponse(status: 200, body: Data(timeOffJSON.utf8))
        }
        let (s, _, _) = session(transport: transport)
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let instant = Date(timeIntervalSince1970: 1_795_430_000) // 2026-11-23 in every time zone near UTC
        let model = TimeOffModel(session: s, now: { instant })
        await model.load()
        guard case .loaded(let timeOff) = model.state else { Issue.record("not loaded"); return }
        #expect(model.year == 2026)
        #expect(!model.canCancel(timeOff.requests[0]), "approved and over")
        #expect(model.canCancel(timeOff.requests[2]), "awaiting a decision")
        await model.cancel(timeOff.requests[0])
        #expect(calls.value == 1, "a request that may not be cancelled is never sent")
        await model.cancel(timeOff.requests[2])
        #expect(s.phase == .signedOut)
    }

    @Test func cancellationFollowsUtcDateAcrossMidnight() throws {
        final class Clock: @unchecked Sendable {
            private let lock = NSLock()
            private var value: Date
            init(_ initial: Date) { self.value = initial }
            func get() -> Date { lock.withLock { value } }
            func set(_ next: Date) { lock.withLock { value = next } }
        }
        let (s, _, _) = session()
        var utc = Calendar(identifier: .gregorian)
        utc.timeZone = TimeZone(secondsFromGMT: 0) ?? .gmt
        let beforeMidnight = try #require(utc.date(from: DateComponents(year: 2026, month: 12, day: 7, hour: 23, minute: 30)))
        let afterMidnight = try #require(utc.date(from: DateComponents(year: 2026, month: 12, day: 8, hour: 0, minute: 30)))
        let clock = Clock(beforeMidnight)
        let model = TimeOffModel(session: s, now: { clock.get() })
        let approved = LeaveRequest(
            pid: "p-utc",
            kind: "annual",
            startOn: CalendarDate(iso: "2026-12-08")!,
            endOn: CalendarDate(iso: "2026-12-09")!,
            days: 2,
            status: "approved",
            reason: nil
        )
        #expect(model.canCancel(approved))
        clock.set(afterMidnight)
        let epochBefore = model.eligibilityEpoch
        model.refreshEligibility()
        #expect(model.eligibilityEpoch != epochBefore)
        #expect(!model.canCancel(approved))
    }

    @Test func aSignInThatCannotBeSavedStillSignsInAndSaysSo() {
        struct Refusing: TokenStore {
            func read() -> String? { nil }
            func write(_ token: String) -> Bool { false }
            func delete() {}
        }
        let defaults = UserDefaults(suiteName: "wpm-test-\(UUID().uuidString)")!
        let s = Session(tokens: Refusing(), defaults: defaults, transport: StubTransport { _ in APIResponse(status: 200, body: Data()) })
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        #expect(s.phase == .signedIn)
        #expect(s.notice == L("signIn.notSaved"))
    }

    @Test(arguments: [200, 503])
    func aLateRefreshCannotReplaceAnotherYear(status: Int) async throws {
        actor HeldRefresh: Transport {
            let started = AsyncStream<Void>.makeStream()
            var reply: CheckedContinuation<APIResponse, Never>?

            func send(_ request: APIRequest) async -> APIResponse {
                if request.url.query == "year=2027" {
                    let next = timeOffJSON.replacingOccurrences(of: "2026", with: "2027")
                    return APIResponse(status: 200, body: Data(next.utf8))
                }
                return await withCheckedContinuation { continuation in
                    reply = continuation
                    started.continuation.yield()
                }
            }

            func finish(_ status: Int) {
                reply?.resume(returning: APIResponse(status: status, body: Data(timeOffJSON.utf8)))
            }
        }
        let transport = HeldRefresh()
        let (s, _, _) = session(transport: transport)
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let model = TimeOffModel(session: s)
        let refresh = Task { await model.load() }
        for await _ in transport.started.stream { break }
        await model.show(year: 2027)
        let newest = model.state
        await transport.finish(status)
        await refresh.value
        guard case .loaded(let data) = newest else { Issue.record("new year did not load"); return }
        #expect(data.year == 2027)
        #expect(model.year == 2027)
        #expect(model.state == newest)
    }

    @Test(arguments: [true, false])
    func aLate401ToAWriteDoesNotEndTheNextSession(cancelling: Bool) async throws {
        actor HeldWrite: Transport {
            let started = AsyncStream<Void>.makeStream()
            var reply: CheckedContinuation<APIResponse, Never>?

            func send(_ request: APIRequest) async -> APIResponse {
                guard request.method == "POST" else { return APIResponse(status: 200, body: Data(timeOffJSON.utf8)) }
                return await withCheckedContinuation { continuation in
                    reply = continuation
                    started.continuation.yield()
                }
            }

            func refuse() { reply?.resume(returning: APIResponse(status: 401, body: Data())) }
        }
        let transport = HeldWrite()
        let (s, _, _) = session(transport: transport)
        s.connect("https://a.example.org")
        s.signIn(token: "first")
        let model = TimeOffModel(session: s, now: { Date(timeIntervalSince1970: 1_795_430_000) })
        await model.load()
        guard case .loaded(let timeOff) = model.state else { Issue.record("not loaded"); return }
        let write = Task {
            if cancelling {
                await model.cancel(timeOff.requests[2])
            } else {
                let day = CalendarDate(iso: "2026-12-28")!
                _ = await model.submit(LeaveDraft(kind: "annual", startOn: day, endOn: day))
            }
        }
        for await _ in transport.started.stream { break }
        s.signOut()
        s.signIn(token: "second")
        await transport.refuse()
        await write.value
        #expect(s.phase == .signedIn)
        #expect(s.token == "second")
        #expect(s.notice == nil)
    }

    @Test func aRefusedCancellationIsKeptForItsRequest() async {
        let (s, _, _) = session(transport: StubTransport { request in
            guard request.method == "POST" else { return APIResponse(status: 200, body: Data(timeOffJSON.utf8)) }
            return APIResponse(status: 422, body: Data(#"{"status":422,"detail":"it has started"}"#.utf8))
        })
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let model = TimeOffModel(session: s, now: { Date(timeIntervalSince1970: 1_795_430_000) })
        await model.load()
        guard case .loaded(let timeOff) = model.state else { Issue.record("not loaded"); return }
        await model.cancel(timeOff.requests[2])
        #expect(model.cancelProblem == TimeOffModel.CancelProblem(pid: "p3", message: "it has started"))
        await model.load()
        #expect(model.cancelProblem == nil)
    }

    @Test func aSentRequestIsConfirmedAndItsYearShown() async {
        final class Asked: @unchecked Sendable {
            private let lock = NSLock()
            private var urls: [URL] = []
            func add(_ url: URL) { lock.withLock { urls.append(url) } }
            var last: URL? { lock.withLock { urls.last } }
        }
        let asked = Asked()
        let (s, _, _) = session(transport: StubTransport { request in
            asked.add(request.url)
            if request.url.path.hasSuffix("/cancel") { return APIResponse(status: 200, body: Data()) }
            guard request.method == "POST" else { return APIResponse(status: 200, body: Data(timeOffJSON.utf8)) }
            let below = String(decoding: request.body ?? Data(), as: UTF8.self).contains("2027-01-06")
            return APIResponse(status: 200, body: Data((below ? #"{"pid":"p9","days":3,"negative_balance":true}"# : "?").utf8))
        })
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let model = TimeOffModel(session: s, now: { Date(timeIntervalSince1970: 1_795_430_000) })
        let start = CalendarDate(iso: "2027-01-04")!
        #expect(await model.submit(LeaveDraft(kind: "annual", startOn: start, endOn: CalendarDate(iso: "2027-01-06")!)) == nil)
        #expect(asked.last?.query == "year=2027", "the year the leave is in")
        #expect(model.notice == L("request.sentBelowBalance"))
        // The service took it and its answer could not be read: it was still sent.
        #expect(await model.submit(LeaveDraft(kind: "annual", startOn: start, endOn: start)) == nil)
        #expect(model.notice == L("request.sent"))
        guard case .loaded(let timeOff) = model.state else { Issue.record("not loaded"); return }
        await model.cancel(timeOff.requests[2])
        #expect(model.notice == L("cancel.done"))
        await model.show(year: 2026)
        #expect(model.notice == nil)
    }

    @Test func aLostAnswerIsRetriedUnderTheSameKey() async {
        final class Keys: @unchecked Sendable {
            private let lock = NSLock()
            private var seen: [String?] = []
            func add(_ key: String?) -> Int { lock.withLock { seen.append(key); return seen.count } }
            var all: [String?] { lock.withLock { seen } }
        }
        let seen = Keys()
        let (s, _, _) = session(transport: StubTransport { request in
            guard request.method == "POST" else { return APIResponse(status: 200, body: Data(timeOffJSON.utf8)) }
            // The first answer is lost on the way back.
            if seen.add(request.headers["Idempotency-Key"]) == 1 { throw URLError(.networkConnectionLost) }
            return APIResponse(status: 200, body: Data(#"{"pid":"p9","days":1,"negative_balance":false}"#.utf8))
        })
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let model = TimeOffModel(session: s)
        let draft = LeaveDraft(kind: "annual", startOn: CalendarDate(iso: "2026-12-28")!, endOn: CalendarDate(iso: "2026-12-28")!)
        #expect(await model.submit(draft) != nil)
        #expect(await model.submit(draft) == nil)
        #expect(await model.submit(draft) == nil)
        #expect(seen.all.count == 3)
        #expect(seen.all[0] != nil && seen.all[0] == seen.all[1], "one action, one key")
        #expect(seen.all[2] != seen.all[1], "asked for again after it succeeded")
    }

    @Test func aDraftWithAProblemIsNotSent() async {
        let calls = Counter()
        let (s, _, _) = session(transport: StubTransport { _ in calls.increment(); return APIResponse(status: 200, body: Data()) })
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let model = TimeOffModel(session: s)
        let problem = await model.submit(LeaveDraft(kind: "annual", startOn: CalendarDate(iso: "2026-07-03")!,
                                                    endOn: CalendarDate(iso: "2026-07-01")!))
        #expect(problem == "The last day must be on or after the first day.")
        #expect(calls.value == 0)
    }

    @Test func theTimeOffScreenRenders() throws {
        let (s, _, _) = session()
        s.connect("https://a.example.org")
        s.signIn(token: "t")
        let timeOff = try JSONDecoder().decode(TimeOff.self, from: Data(timeOffJSON.utf8))
        let model = TimeOffModel(session: s)
        let view = TimeOffContent(timeOff: timeOff, model: model) { _ in }.frame(width: 390, height: 1600)
        let renderer = ImageRenderer(content: view)
        #expect(renderer.cgImage != nil)
    }
}

final class Counter: @unchecked Sendable {
    private let lock = NSLock()
    private var n = 0
    func increment() { lock.withLock { n += 1 } }
    var value: Int { lock.withLock { n } }
}

final class StubTransport: Transport, @unchecked Sendable {
    let respond: @Sendable (APIRequest) throws -> APIResponse
    init(_ respond: @escaping @Sendable (APIRequest) throws -> APIResponse) { self.respond = respond }
    func send(_ request: APIRequest) async throws -> APIResponse { try respond(request) }
}

let timeOffJSON = #"""
{"unit":"calendar_days","as_of":"2026-11-23","year":2026,
 "balances":[{"kind":"annual","year":2026,"entitled":25,"used":10,"taken":8,"booked":2,"requested":3,"remaining":15,"remaining_if_requested_approved":12},
             {"kind":"unpaid","year":2026,"entitled":null,"used":0,"taken":0,"booked":0,"requested":1,"remaining":null,"remaining_if_requested_approved":null}],
 "requests":[{"pid":"p1","kind":"annual","start_on":"2026-08-03","end_on":"2026-08-07","days":5,"status":"approved","reason":"Family visit"},
             {"pid":"p2","kind":"sick","start_on":"2026-09-14","end_on":"2026-09-15","days":2,"status":"approved","reason":null},
             {"pid":"p3","kind":"annual","start_on":"2026-12-21","end_on":"2026-12-23","days":3,"status":"requested","reason":null}],
 "history":[{"year":2025,"absences":[{"kind":"annual","absences":4,"days":22}]}],
 "derivation":"remaining = days allowed less the days already subtracted for approved requests."}
"""#

/// The addresses requests were sent to.
final class Asked: @unchecked Sendable {
    private let lock = NSLock()
    private var seen: [URL] = []
    func add(_ url: URL) { lock.withLock { seen.append(url) } }
    var urls: [URL] { lock.withLock { seen } }
}

/// Answers a token request after running `whileInFlight`, as a slow exchange does.
@MainActor
final class HeldAnswer {
    var whileInFlight: () -> Void = {}

    struct Held: Transport {
        let answer: HeldAnswer
        let asked: Asked
        func send(_ request: APIRequest) async throws -> APIResponse {
            asked.add(request.url)
            await MainActor.run { answer.whileInFlight() }
            return APIResponse(status: 200, body: Data(#"{"access_token":"TOKEN-OF-A"}"#.utf8))
        }
    }

    func transport(recording asked: Asked) -> Held { Held(answer: self, asked: asked) }
}
