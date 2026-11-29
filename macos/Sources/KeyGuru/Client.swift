import Darwin
import Foundation

enum ClientError: LocalizedError {
    case message(String)
    var errorDescription: String? { if case .message(let text) = self { return text }; return nil }
}

struct ServiceClient {
    let directory: URL
    init(directory override:URL? = nil) {
        if let override { directory=override }
        else if let path = ProcessInfo.processInfo.environment["KEYGURU_DATA_DIR"] {
            directory = URL(fileURLWithPath: path)
        } else {
            directory = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/KeyGuru")
        }
    }

    func request(_ request: [String: Any]) async throws -> ServiceReply {
        let (reply,_) = try await response(request,after:nil)
        return reply!
    }
    func snapshot(after previous:Data?) async throws -> (ServiceReply?,Data) {
        try await response(["op":"snapshot"],after:previous)
    }
    private func response(_ request:[String:Any],after previous:Data?) async throws -> (ServiceReply?,Data) {
        let data = try JSONSerialization.data(withJSONObject: request) + Data([10])
        let path = directory.appendingPathComponent("control.sock").path
        return try await Task.detached(priority: .userInitiated) {
            let response = try Self.exchange(data, path: path)
            if response == previous { return (nil,response) }
            let reply = try JSONDecoder().decode(ServiceReply.self, from: response)
            guard reply.ok else { throw ClientError.message(reply.error ?? "Service request failed.") }
            return (reply,response)
        }.value
    }

    private static func exchange(_ data: Data, path: String) throws -> Data {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { throw failure() }
        defer { close(fd) }
        var timeout = timeval(tv_sec: 20, tv_usec: 0)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout.size(ofValue: timeout)))
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &timeout, socklen_t(MemoryLayout.size(ofValue: timeout)))
        var noPipe: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &noPipe, socklen_t(MemoryLayout.size(ofValue: noPipe)))
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8) + [0]
        guard bytes.count <= MemoryLayout.size(ofValue: address.sun_path) else { throw ClientError.message("Service path is too long.") }
        withUnsafeMutableBytes(of: &address.sun_path) { target in target.copyBytes(from: bytes) }
        address.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
        let result = withUnsafePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) }
        }
        guard result == 0 else { throw failure() }
        try data.withUnsafeBytes { buffer in
            var offset = 0
            while offset < data.count {
                let count = send(fd, buffer.baseAddress!.advanced(by: offset), data.count - offset, 0)
                if count < 0 && errno == EINTR { continue }
                guard count > 0 else { throw failure() }
                offset += count
            }
        }
        var response = Data(), buffer = [UInt8](repeating: 0, count: 8192)
        while response.count < 4_000_000 {
            let count = recv(fd, &buffer, buffer.count, 0)
            if count < 0 && errno == EINTR { continue }
            guard count > 0 else { throw ClientError.message("The service closed the connection or did not respond.") }
            response.append(contentsOf: buffer[..<count])
            if response.last == 10 { return response }
        }
        throw ClientError.message("Service response exceeded the size limit.")
    }
    private static func failure() -> ClientError { .message(String(cString: strerror(errno))) }
}
