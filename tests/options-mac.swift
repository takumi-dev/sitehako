// macOS can constrain native select controls even when Chromium sizes them correctly.
import AppKit
import WebKit

final class OptionsCheck: NSObject, WKNavigationDelegate {
    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) {
        view.callAsyncJavaScript("""
            const wait = () => new Promise(resolve => setTimeout(resolve, 50))
            while (!document.querySelector('.bar [aria-expanded]')) await wait()
            document.querySelector('.bar [aria-expanded]').click()
            while (!document.querySelector('.options select')) await wait()
            const bounds = selector => document.querySelector(selector).getBoundingClientRect()
            const limit = bounds('.options input[type=number]')
            const depth = bounds('.options select')
            const arrow = bounds('.depth-field svg')
            if (depth.height !== limit.height || depth.height < 40 ||
                Math.abs(depth.width - limit.width) > 1 || depth.top !== limit.top ||
                arrow.left < depth.left || arrow.right > depth.right ||
                Math.abs(arrow.top + arrow.height / 2 - depth.top - depth.height / 2) > 1)
              throw Error('Misaligned page limit and link depth fields')
            return [limit.width, limit.height, depth.width, depth.height]
            """, arguments: [:], in: nil, in: .page) { result in
            switch result {
            case .success(let dimensions):
                print("WKWebView field sizes (limit w/h, depth w/h):", dimensions)
                exit(0)
            case .failure(let error):
                print("WKWebView layout check failed", error)
                exit(1)
            }
        }
    }
}

let app = NSApplication.shared
let check = OptionsCheck()
let config = WKWebViewConfiguration()
config.websiteDataStore = .nonPersistent()
let view = WKWebView(frame: NSRect(x: 0, y: 0, width: 1160, height: 820), configuration: config)
view.navigationDelegate = check
let file = URL(fileURLWithPath: CommandLine.arguments[1])
view.loadFileURL(file, allowingReadAccessTo: file)
DispatchQueue.main.asyncAfter(deadline: .now() + 20) {
    print("WKWebView layout check timed out")
    exit(1)
}
app.run()
