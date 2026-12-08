// Safari's counterpart to adt-host: browser.runtime.sendNativeMessage in the
// extension arrives here, and the URL is passed on to the desktop app.
import Foundation
import SafariServices
import os.log

final class SafariWebExtensionHandler: NSObject, NSExtensionRequestHandling {
    private let log = OSLog(subsystem: "com.antidoomscroll.timer.safari-extension", category: "handler")

    func beginRequest(with context: NSExtensionContext) {
        let request = context.inputItems.first as? NSExtensionItem
        let message = request?.userInfo?[SFExtensionMessageKey]

        var sent = false
        if let line = Forwarder.line(for: message) {
            sent = Forwarder.send(line)
            if !sent {
                os_log(.info, log: log, "desktop app not reachable on 127.0.0.1:%d", Forwarder.port)
            }
        }

        let response = NSExtensionItem()
        response.userInfo = [SFExtensionMessageKey: ["ok": sent]]
        context.completeRequest(returningItems: [response], completionHandler: nil)
    }
}
