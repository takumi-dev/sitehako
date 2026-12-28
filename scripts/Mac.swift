import AppKit
import WebKit

// Local preview shell when the cross-platform Tauri toolchain is unavailable.
// Only bundled HTML is loaded. The Rust child owns the user-selected folders.
final class Shell: NSObject, NSApplicationDelegate, WKScriptMessageHandlerWithReply, WKNavigationDelegate {
    let process = Process()
    let input = Pipe()
    let output = Pipe()
    let queue = DispatchQueue(label: "app.engine")
    var window: NSWindow!
    var page: WKWebView!

    func applicationDidFinishLaunching(_ note: Notification) {
        let bundle = Bundle.main
        process.executableURL = bundle.executableURL!.deletingLastPathComponent().appendingPathComponent("sitehako-core")
        process.standardInput = input
        process.standardOutput = output
        do { try process.run() } catch { NSApp.presentError(error); NSApp.terminate(nil); return }
        let config = WKWebViewConfiguration()
        config.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "sitehako")
        page = WKWebView(frame: .zero, configuration: config)
        page.navigationDelegate = self
        window = NSWindow(contentRect: NSRect(x:0,y:0,width:1160,height:820),styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
        window.contentView = page
        window.title = "SiteHako"
        window.minSize = NSSize(width:740,height:620)
        window.center()
        window.isReleasedWhenClosed = false
        window.makeKeyAndOrderFront(nil)
        guard let file = bundle.url(forResource:"standalone",withExtension:"html") else {NSApp.terminate(nil);return}
        page.loadFileURL(file,allowingReadAccessTo:file)
        let menu = NSMenu()
        let app = NSMenuItem()
        menu.addItem(app)
        app.submenu = NSMenu()
        app.submenu?.addItem(withTitle:"Quit SiteHako",action:#selector(NSApplication.terminate(_:)),keyEquivalent:"q")
        let edit = NSMenuItem()
        menu.addItem(edit)
        edit.submenu = NSMenu(title:"Edit")
        for (title,selector,key) in [("Copy","copy:","c"),("Paste","paste:","v"),("Cut","cut:","x"),("Select All","selectAll:","a"),("Undo","undo:","z")] {
            edit.submenu?.addItem(withTitle:title,action:NSSelectorFromString(selector),keyEquivalent:key)
        }
        NSApp.mainMenu=menu
        NSApp.activate(ignoringOtherApps:true)
    }
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.request.url == Bundle.main.url(forResource:"standalone",withExtension:"html") ? .allow : .cancel)
    }
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage, replyHandler: @escaping (Any?, String?) -> Void) {
        guard message.frameInfo.isMainFrame,let fields=message.body as? [String], !fields.isEmpty, fields.allSatisfy({$0.rangeOfCharacter(from:.controlCharacters)==nil}) else { replyHandler(nil,"args"); return }
        queue.async { [self] in
            do {
                try input.fileHandleForWriting.write(contentsOf: Data((fields.joined(separator:"\t")+"\n").utf8))
                var data=Data()
                repeat {
                    let bytes=output.fileHandleForReading.availableData
                    if bytes.isEmpty { throw CocoaError(.fileReadUnknown) }
                    data.append(bytes)
                } while data.last != 10
                let values=String(decoding:data.dropLast(),as:UTF8.self).components(separatedBy:"\t")
                DispatchQueue.main.async { replyHandler(values,nil) }
            } catch { DispatchQueue.main.async {replyHandler(nil,"io")} }
        }
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender:NSApplication)->Bool { true }
    func applicationWillTerminate(_ n: Notification) { try? input.fileHandleForWriting.close() }
}
let app=NSApplication.shared
let shell=Shell()
app.setActivationPolicy(.regular)
app.delegate=shell
app.run()
