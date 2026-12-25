import Foundation
import Testing
@testable import WPMCore

@Suite struct ActionKeysTests {
    let connection = try! Connection.parse("https://wpm.example.org").get()
    let start = Date(timeIntervalSince1970: 1_798_100_000)

    func ask(_ day: String) -> APIRequest {
        Endpoints.requestLeave(connection, token: "t",
                               draft: LeaveDraft(kind: "annual", startOn: CalendarDate(iso: day)!, endOn: CalendarDate(iso: day)!))
    }

    @Test func theSameActionKeepsItsKeyUntilSomethingSucceeds() {
        var keys = ActionKeys()
        let first = keys.key(for: ask("2027-07-01"), now: start)
        #expect(keys.key(for: ask("2027-07-01"), now: start.addingTimeInterval(60)) == first, "a retry")
        #expect(keys.key(for: ask("2027-07-02"), now: start) != first, "a changed draft is another action")
        #expect(keys.key(for: ask("2027-07-01"), now: start) == first, "and does not disturb the first")
        keys.succeeded()
        #expect(keys.key(for: ask("2027-07-01"), now: start) != first, "asked for again on purpose")
    }

    @Test func failureRestartsTheRetryWindow() {
        var keys = ActionKeys()
        let request = ask("2027-07-01")
        let key = keys.key(for: request, now: start)
        keys.failed(request, now: start)
        #expect(keys.key(for: request, now: start.addingTimeInterval(530)) == key)
        keys.failed(request, now: start.addingTimeInterval(540))
        #expect(keys.key(for: request, now: start.addingTimeInterval(660)) == key)
        #expect(keys.key(for: request, now: start.addingTimeInterval(1140)) != key)
    }

    @Test func aKeyIsNotKeptForLong() {
        var keys = ActionKeys()
        let first = keys.key(for: ask("2027-07-01"), now: start)
        #expect(keys.key(for: ask("2027-07-01"), now: start.addingTimeInterval(ActionKeys.retryWithin)) != first)
    }

    @Test func aKeyIsOneTheServiceAccepts() {
        var keys = ActionKeys()
        let key = keys.key(for: ask("2027-07-01"), now: start)
        #expect((16...64).contains(key.count))
        #expect(key.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-") })
    }

    @Test func theWriteCarriesItsKeyAndAReadNone() async throws {
        let transport = StubTransport { _ in APIResponse(status: 200, body: Data(timeOffJSON.utf8)) }
        let client = WPMClient(connection: connection, token: "t", transport: transport)
        try await client.cancelLeave(pid: "p", key: "a-key-of-the-action")
        _ = try await client.timeOff(year: nil)
        #expect(transport.requests.map { $0.headers["Idempotency-Key"] } == ["a-key-of-the-action", nil])
        #expect(transport.requests[0].headers["Authorization"] == "Bearer t")
    }
}
