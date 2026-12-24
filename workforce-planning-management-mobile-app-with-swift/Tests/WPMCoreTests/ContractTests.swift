// The messages the service and both apps share (WPM-T794). The service's own test answers with these files
// (`tests/enforcement/mobile_contract.rs`), so a change of shape on either side fails a test.
import Foundation
import Testing
@testable import WPMCore

@Suite struct ContractTests {
    /// One of the service's files, found from this one: both are in the same repository.
    static func file(_ name: String) throws -> Data {
        var root = URL(filePath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        return try Data(contentsOf: root
            .appending(path: "workforce-planning-management-service-with-rust/tests/contracts/mobile")
            .appending(path: name))
    }

    /// The JSON without its `null` members, which a written model leaves out.
    static func withoutNulls(_ value: Any) -> Any {
        if let object = value as? [String: Any] {
            return object.filter { !($0.value is NSNull) }.mapValues(withoutNulls)
        }
        if let list = value as? [Any] { return list.map(withoutNulls) }
        return value
    }

    static func same(_ a: Data, _ b: Data) throws -> Bool {
        let (a, b) = try (JSONSerialization.jsonObject(with: a), JSONSerialization.jsonObject(with: b))
        return (withoutNulls(a) as AnyObject).isEqual(withoutNulls(b) as AnyObject)
    }

    @Test func everyMemberOfTheTimeOffIsRead() throws {
        let data = try Self.file("time-off.json")
        let timeOff = try WPMClient.decode(TimeOff.self, from: APIResponse(status: 200, body: data))
        #expect(try Self.same(JSONEncoder().encode(timeOff), data), "a member the service sends is not in the model")
        let annual = try #require(timeOff.balances.first { $0.kind == "annual" })
        #expect(annual.entitled == 25 && annual.remaining == 20 && annual.remainingIfRequestedApproved == 17)
        let unpaid = try #require(timeOff.balances.first { $0.kind == "unpaid" })
        #expect(unpaid.entitled == nil && unpaid.remaining == nil, "no allowance is unknown, not zero")
        #expect(timeOff.requests.first { $0.kind == "sick" }?.reason == nil)
    }

    @Test func theAppAsksForLeaveInTheWordsTheServiceTakes() throws {
        let draft = LeaveDraft(kind: "annual", startOn: CalendarDate(iso: "2025-11-03")!,
                               endOn: CalendarDate(iso: "2025-11-05")!, reason: "Family visit")
        let connection = try Connection.parse("https://wpm.example.org").get()
        let body = try #require(Endpoints.requestLeave(connection, token: "t", draft: draft).body)
        #expect(try Self.same(body, Self.file("leave-request.json")))
    }

    @Test func theAnswerToARequestIsRead() throws {
        let response = try APIResponse(status: 200, body: Self.file("leave-requested.json"))
        #expect(try WPMClient.decode(LeaveRequestCreated.self, from: response)
            == LeaveRequestCreated(pid: "0f9f3a52-1111-4000-8000-0000000000ff", days: 3, negativeBalance: false))
    }

    @Test func aRefusalIsReadInTheServicesWords() throws {
        let response = try APIResponse(status: 422, body: Self.file("refused.json"))
        do {
            try WPMClient.check(response)
            Issue.record("expected a refusal")
        } catch {
            guard case .refused(422, let problem?) = error else { Issue.record("got \(error)"); return }
            #expect(problem.code == "unprocessable" && problem.status == 422)
            #expect(problem.message == "end_on 2025-11-01 is before start_on 2025-11-03")
        }
    }
}
