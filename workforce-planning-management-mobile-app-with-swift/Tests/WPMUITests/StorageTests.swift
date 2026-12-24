// How the token is kept and how a request is sent (WPM-R281, WPM-D227, WPM-T794). The Keychain itself is not opened here: a
// test run would write to the Keychain of the person at this Mac. What is checked is the item that would be written.
import Foundation
import Network
import Security
import Testing
import WPMCore
@testable import WPMUI

@Suite struct TokenStoreTests {
    @Test func theTokenIsForThisDeviceWhileItIsUnlocked() {
        let item = KeychainTokenStore(service: "test").item("v4.public.t")
        #expect(item[kSecAttrAccessible as String] as! CFString == kSecAttrAccessibleWhenUnlockedThisDeviceOnly)
        #expect(item[kSecAttrSynchronizable as String] == nil, "never in iCloud Keychain")
        #expect(item[kSecValueData as String] as? Data == Data("v4.public.t".utf8))
        #expect(item[kSecClass as String] as! CFString == kSecClassGenericPassword)
        #expect(item[kSecAttrService as String] as? String == "test")
    }

    @Test func itIsLookedForAndRemovedByNameAlone() {
        let query = KeychainTokenStore(service: "test").query
        #expect(query[kSecValueData as String] == nil)
        #expect(Set(query.keys) == [kSecClass as String, kSecAttrService as String, kSecAttrAccount as String])
    }
}

/// A service on this machine that gives every request the same answer and keeps what it was sent.
final class LocalService: @unchecked Sendable {
    private let listener: NWListener
    private let queue = DispatchQueue(label: "local-service")
    private var received: [String] = []
    private let answer: String

    init(_ answer: String) throws {
        self.answer = answer
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: parameters)
    }

    var requests: [String] { queue.sync { received } }

    func start() async throws -> URL {
        listener.newConnectionHandler = { [weak self] connection in
            guard let self else { return }
            connection.start(queue: queue)
            read(connection, so: Data())
        }
        let port: NWEndpoint.Port = try await withCheckedThrowingContinuation { continuation in
            listener.stateUpdateHandler = { [listener] state in
                switch state {
                case .ready:
                    listener.stateUpdateHandler = nil
                    continuation.resume(returning: listener.port!)
                case .failed(let error), .waiting(let error):
                    listener.stateUpdateHandler = nil
                    continuation.resume(throwing: error)
                default: break
                }
            }
            listener.start(queue: queue)
        }
        return URL(string: "http://127.0.0.1:\(port.rawValue)/api/me/time-off")!
    }

    func stop() { listener.cancel() }

    private func read(_ connection: NWConnection, so far: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65536) { [weak self] data, _, done, error in
            guard let self else { return }
            let all = far + (data ?? Data())
            let text = String(decoding: all, as: UTF8.self)
            guard error == nil, !done || !all.isEmpty else { return connection.cancel() }
            let parts = text.components(separatedBy: "\r\n\r\n")
            let length = parts[0].split(separator: "\r\n")
                .first { $0.lowercased().hasPrefix("content-length:") }
                .flatMap { Int($0.split(separator: ":")[1].trimmingCharacters(in: .whitespaces)) } ?? 0
            guard parts.count > 1, parts[1].utf8.count >= length else { return read(connection, so: all) }
            received.append(text)
            connection.send(content: Data(answer.utf8), completion: .contentProcessed { _ in connection.cancel() })
        }
    }
}

@Suite struct TransportTests {
    @Test func aRequestGoesOutWholeAndItsAnswerComesBack() async throws {
        let service = try LocalService("HTTP/1.1 422 X\r\nContent-Length: 5\r\nConnection: close\r\n\r\nwords")
        let url = try await service.start()
        defer { service.stop() }
        let answer = try await URLSessionTransport().send(APIRequest(
            method: "POST", url: url, headers: ["Authorization": "Bearer t", "Accepts-version": "1.0", "Idempotency-Key": "k"],
            body: Data(#"{"kind":"annual"}"#.utf8)))
        #expect(answer == APIResponse(status: 422, body: Data("words".utf8)), "a refusal is an answer, not a failure")
        let sent = try #require(service.requests.first)
        #expect(sent.hasPrefix("POST /api/me/time-off HTTP/1.1\r\n"))
        for header in ["authorization: bearer t", "accepts-version: 1.0", "idempotency-key: k"] {
            #expect(sent.lowercased().contains("\r\n\(header)\r\n"), "\(header) is missing")
        }
        #expect(sent.hasSuffix(#"{"kind":"annual"}"#))
    }

    @Test func aRedirectIsNotFollowed() async throws {
        let elsewhere = try LocalService("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
        let target = try await elsewhere.start()
        defer { elsewhere.stop() }
        let service = try LocalService(
            "HTTP/1.1 302 Found\r\nLocation: \(target)\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        let url = try await service.start()
        defer { service.stop() }
        let answer = try await URLSessionTransport().send(
            APIRequest(method: "GET", url: url, headers: ["Authorization": "Bearer t"], body: nil))
        #expect(answer.status == 302)
        #expect(elsewhere.requests.isEmpty, "the token went to another address")
    }

    @Test func noAnswerIsAFailure() async throws {
        let service = try LocalService("")
        let url = try await service.start()
        defer { service.stop() }
        await #expect(throws: (any Error).self) {
            try await URLSessionTransport().send(APIRequest(method: "GET", url: url, headers: [:], body: nil))
        }
    }

    @Test func nothingIsKeptOnTheDevice() {
        let configuration = URLSessionTransport().session.configuration
        #expect(configuration.urlCache == nil && configuration.httpCookieStorage == nil)
        #expect(configuration.requestCachePolicy == .reloadIgnoringLocalCacheData)
    }
}
