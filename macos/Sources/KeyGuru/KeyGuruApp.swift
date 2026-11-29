import AppKit
import SwiftUI

@main
struct KeyGuruApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @StateObject private var model = ServiceModel()
    var body: some Scene {
        WindowGroup {
            ContentView(model: model)
                .frame(minWidth: 720, minHeight: 500)
                .onAppear { delegate.model = model; model.begin() }
        }
        .defaultSize(width: 1060, height: 720)
        .commands {
            CommandGroup(after: .appInfo) {
                Button("Refresh Keyboard") { Task { await model.perform(["op":"refresh"]) } }
                    .keyboardShortcut("r", modifiers: .command)
            }
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    weak var model: ServiceModel?
    func applicationDidFinishLaunching(_ notification:Notification) {
        if let url=Bundle.main.url(forResource:"AppIcon",withExtension:"png"),let icon=NSImage(contentsOf:url) {NSApp.applicationIconImage=icon}
    }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let model, !model.keepRunning, model.loginStatus != .enabled, model.reply?.workbench?.job.active != true else { return .terminateNow }
        Task { await model.stop(); sender.reply(toApplicationShouldTerminate: true) }
        return .terminateLater
    }
}
