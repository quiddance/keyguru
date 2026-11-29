import AppKit
import SwiftUI

struct NavigatorCompanionLink:View {
    static let guide=URL(string:"https://www.zsa.io/navigator/trackpad/getting-started")!
    @State private var launchError:String?
    private var application:URL? {
        let installed=URL(fileURLWithPath:"/Applications/Navigator.app")
        return FileManager.default.fileExists(atPath:installed.path) ? installed:NSWorkspace.shared.urlForApplication(withBundleIdentifier:"io.zsa.navigator")
    }
    var body:some View {
        VStack(alignment:.leading,spacing:8) {
            Text("Mac trackpad settings").font(.body.weight(.medium))
            Text("Use ZSA’s Navigator companion app for cursor speed, tapping, dragging, and scrolling.").font(.callout).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
            Button(application == nil ? "Get ZSA Navigator…":"Open ZSA Navigator…",action:open).buttonStyle(.link).foregroundStyle(Theme.action)
            Text("Open All Settings from Navigator’s menu-bar icon.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
            if let launchError {
                Text(launchError).font(.callout).foregroundStyle(.red).fixedSize(horizontal:false,vertical:true)
                Link("Navigator setup guide",destination:Self.guide)
            }
        }
    }
    private func open() {
        launchError=nil
        guard let application else {
            if !NSWorkspace.shared.open(Self.guide) {launchError="Couldn’t open the Navigator setup guide."}
            return
        }
        NSWorkspace.shared.openApplication(at:application,configuration:.init()) {_,error in
            if let error {Task {@MainActor in launchError=error.localizedDescription}}
        }
    }
}
