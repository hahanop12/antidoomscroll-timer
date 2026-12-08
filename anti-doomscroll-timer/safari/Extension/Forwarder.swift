// Sends one video URL to the desktop app, the same way adt-host does:
// a line {"url": "..."}\n over TCP to 127.0.0.1:9005.
import Foundation

enum Forwarder {
    static let port: UInt16 = 9005
    static let maxURLLength = 2048

    /// The line for a message from the extension, or nil if the message is not {url: string}.
    static func line(for message: Any?) -> Data? {
        guard let dict = message as? [String: Any],
              let url = dict["url"] as? String,
              !url.isEmpty, url.count <= maxURLLength,
              var data = try? JSONSerialization.data(withJSONObject: ["url": url], options: [.withoutEscapingSlashes])
        else { return nil }
        data.append(0x0A)
        return data
    }

    /// Writes the line to the app. Returns false if the app is not running or the write failed.
    @discardableResult
    static func send(_ line: Data, port: UInt16 = port) -> Bool {
        let fd = socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { return false }
        defer { close(fd) }

        var timeout = timeval(tv_sec: 2, tv_usec: 0)
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
        var noSigPipe: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &noSigPipe, socklen_t(MemoryLayout<Int32>.size))

        var address = sockaddr_in()
        address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        address.sin_family = sa_family_t(AF_INET)
        address.sin_port = port.bigEndian
        address.sin_addr.s_addr = inet_addr("127.0.0.1")
        let connected = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        guard connected == 0 else { return false }

        return line.withUnsafeBytes { buffer in
            var offset = 0
            while offset < buffer.count {
                let written = write(fd, buffer.baseAddress! + offset, buffer.count - offset)
                if written <= 0 { return false }
                offset += written
            }
            return true
        }
    }
}
