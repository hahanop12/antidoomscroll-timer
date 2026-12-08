// Tests for Forwarder.swift. Run with: node safari/build.mjs --test
import Foundation

var failures = 0
func check(_ ok: Bool, _ name: String) {
    print("\(ok ? "ok  " : "FAIL") \(name)")
    if !ok { failures += 1 }
}

// line(for:)
let line = Forwarder.line(for: ["url": "https://www.youtube.com/shorts/abc"])
check(line.flatMap { String(data: $0, encoding: .utf8) } == "{\"url\":\"https://www.youtube.com/shorts/abc\"}\n", "line is JSON plus newline")
check(Forwarder.line(for: ["url": 5]) == nil, "rejects non-string url")
check(Forwarder.line(for: ["other": "x"]) == nil, "rejects missing url")
check(Forwarder.line(for: ["url": ""]) == nil, "rejects empty url")
check(Forwarder.line(for: ["url": String(repeating: "a", count: 2049)]) == nil, "rejects overlong url")
check(Forwarder.line(for: "https://www.youtube.com/shorts/abc") == nil, "rejects bare string")

// send(_:port:) against a local listener on a free port
func listen() -> (fd: Int32, port: UInt16) {
    let fd = socket(AF_INET, SOCK_STREAM, 0)
    var address = sockaddr_in()
    address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
    address.sin_family = sa_family_t(AF_INET)
    address.sin_addr.s_addr = inet_addr("127.0.0.1")
    _ = withUnsafePointer(to: &address) {
        $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) }
    }
    Darwin.listen(fd, 1)
    var length = socklen_t(MemoryLayout<sockaddr_in>.size)
    _ = withUnsafeMutablePointer(to: &address) {
        $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { getsockname(fd, $0, &length) }
    }
    return (fd, UInt16(bigEndian: address.sin_port))
}

let server = listen()
check(Forwarder.send(line!, port: server.port), "send succeeds while the app listens")
let client = accept(server.fd, nil, nil)
var buffer = [UInt8](repeating: 0, count: 256)
let count = read(client, &buffer, buffer.count)
check(count > 0 && Data(buffer[0..<count]) == line!, "app receives exactly the line")
close(client)
close(server.fd)
check(!Forwarder.send(line!, port: server.port), "send fails when nothing listens")

if failures > 0 {
    print("\(failures) failed")
    exit(1)
}
print("all passed")
