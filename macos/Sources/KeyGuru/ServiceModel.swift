import AppKit
import ServiceManagement
import SwiftUI

@MainActor
final class ServiceModel: ObservableObject {
    @Published var reply: ServiceReply?
    @Published var draft: EditorDocument?
    @Published var error: String?
    @Published var busy = false
    @Published var running = false
    @Published var loginStatus = SMAppService.Status.notRegistered
    @AppStorage("keepServiceRunning") var keepRunning = false
    let client:ServiceClient
    let oryxAccount=OryxAccount()
    private let agent = SMAppService.agent(plistName: "io.keyguru.service.plist")
    private var process: Process?
    private var polling: Task<Void, Never>?
    private var lastSnapshot:Data?
    private var nextLoginCheck=Date.distantPast
    private var commandGeneration=0
    var liveUpdates=true
    var state: KeyboardState? { reply?.state }
    var jobActive:Bool {reply?.workbench?.job.active == true}

    init(client:ServiceClient = ServiceClient()) {self.client=client}

    func begin() {
        guard polling == nil else { return }
        polling = Task {
            await refresh()
            if !running { await start() }
            while !Task.isCancelled {
                await refresh()
                try? await Task.sleep(for: .milliseconds(NSApp.isActive && liveUpdates ? 80:500))
            }
        }
    }
    func refresh() async {
        if Date.now>=nextLoginCheck {
            let status=agent.status
            if loginStatus != status {loginStatus=status}
            nextLoginCheck=Date.now.addingTimeInterval(5)
        }
        let generation=commandGeneration
        do {
            let (changed,bytes)=try await client.snapshot(after:lastSnapshot)
            guard generation==commandGeneration else{return}
            lastSnapshot=bytes
            if let changed {reply=changed}
            if !running {running=true}
        } catch {
            guard generation==commandGeneration else{return}
            lastSnapshot=nil
            if running {running=false}
            if reply != nil {reply=nil}
        }
    }
    func perform(_ request: [String:Any]) async {
        commandGeneration += 1
        busy = true; defer { busy = false }
        do { reply = try await client.request(request); if let document=reply?.draft {draft=document}; running = true; error = nil }
        catch { self.error = error.localizedDescription }
    }
    func setConfig(_ change: (inout ServiceConfig) -> Void) async {
        guard !busy else { return }
        guard var config = state?.config else { return }
        change(&config)
        do {
            let value = try JSONSerialization.jsonObject(with: JSONEncoder().encode(config))
            await perform(["op":"set_config","config":value])
        } catch { self.error = error.localizedDescription }
    }
    func start() async {
        guard !running else { return }
        busy = true; defer { busy = false }
        do {
            if agent.status == .enabled {
                try await launchControl(["kickstart", "gui/\(getuid())/io.keyguru.service"])
            } else {
                let executable = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/keygurud")
                guard FileManager.default.isExecutableFile(atPath: executable.path) else { throw ClientError.message("The Rust service is missing. Build the complete KeyGuru.app using scripts/build-macos.sh.") }
                let process = Process()
                process.executableURL = executable
                process.arguments = ["--data-dir",client.directory.path]
                // A spawned service can remain alive after the SwiftUI process exits.
                process.standardOutput = FileHandle.nullDevice
                process.standardError = FileHandle.nullDevice
                try process.run()
                self.process = process
            }
            for _ in 0..<30 {
                try await Task.sleep(for: .milliseconds(100)); await refresh()
                if running { error = nil; return }
            }
            throw ClientError.message("The service did not start. Check for another KeyGuru process or a damaged configuration file.")
        } catch { self.error = error.localizedDescription }
    }
    func stop() async {
        guard !jobActive else {error="Wait for the firmware job to finish, or cancel it before writing starts.";return}
        busy = true; defer { busy = false }
        do {
            if running || FileManager.default.fileExists(atPath:client.directory.appendingPathComponent("control.sock").path) { _ = try await client.request(["op":"shutdown"]) }
            if agent.status == .enabled || agent.status == .requiresApproval { try await agent.unregister() }
            for _ in 0..<30 {
                await refresh(); if !running { break }
                try? await Task.sleep(for: .milliseconds(100))
            }
            process = nil
            await refresh()
        } catch { self.error = error.localizedDescription }
    }
    func restart() async {
        let atLogin = loginStatus == .enabled || loginStatus == .requiresApproval
        await stop()
        guard !running else { return }
        if atLogin { await setLogin(true) }
        else { await start() }
    }
    func setLogin(_ enabled: Bool) async {
        guard !jobActive else {error="Wait for the firmware job to finish before changing startup at login.";return}
        do {
            await stop()
            guard !running else {return}
            if enabled {
                try agent.register()
                keepRunning = true
            } else { await start() }
            loginStatus = agent.status
        } catch { self.error = error.localizedDescription }
    }
    private func launchControl(_ arguments: [String]) async throws {
        let status = try await Task.detached {
            let task = Process(); task.executableURL = URL(fileURLWithPath: "/bin/launchctl")
            task.arguments = arguments; task.standardOutput = FileHandle.nullDevice; task.standardError = FileHandle.nullDevice
            try task.run(); task.waitUntilExit(); return task.terminationStatus
        }.value
        guard status == 0 else { throw ClientError.message("macOS could not start the login service. Review Login Items in System Settings.") }
    }
}
