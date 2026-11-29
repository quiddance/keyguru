import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct FirmwareView:View {
    @ObservedObject var model:ServiceModel
    @State private var target=0x1977
    @State private var firmware:URL?
    @State private var confirmFlash=false
    private var selectedTarget:KeyboardTarget {KeyboardTarget.all.first{$0.pid==target} ?? KeyboardTarget.all[0]}
    private var active:Bool {model.jobActive}
    private var supported:Bool {model.reply?.workbench?.flashing ?? model.reply?.workbench?.localBuilds ?? false}
    var body:some View {
        Form {
            Section {
                HStack(alignment:.top,spacing:18) {
                    BrandMark(size:76)
                    VStack(alignment:.leading,spacing:6) {
                        Text("Flash a firmware file.").font(.system(size:26,weight:.semibold,design:.rounded))
                        Text("Choose a firmware binary for your exact keyboard revision. Build your edited layout from Layout Studio.").foregroundStyle(.secondary)
                    }
                }.padding(.vertical,8)
            }
            Section("Firmware") {
                Picker("Keyboard revision",selection:$target){ForEach(KeyboardTarget.all){Text($0.name).tag($0.pid)}}
                HStack {
                    VStack(alignment:.leading,spacing:4) {
                        Text(firmware?.lastPathComponent ?? "No firmware selected")
                        if let firmware {Text(firmware.deletingLastPathComponent().path).font(.caption).foregroundStyle(.secondary).textSelection(.enabled)}
                    }
                    Spacer()
                    Button("Choose Firmware…",action:chooseFile)
                }
                Button("Flash Keyboard…"){confirmFlash=true}.buttonStyle(.borderedProminent).tint(Theme.actionFill).disabled(firmware==nil || !supported || !model.running || model.busy)
                Text("Connect the keyboard and put it into boot mode with its physical reset button. Keep it connected until flashing finishes.").font(.callout).foregroundStyle(.secondary)
                if !supported {Text("Flashing is unavailable in this app build.").foregroundStyle(.secondary)}
            }.disabled(active)
            if let job=model.reply?.workbench?.job,!job.phase.isEmpty {
                Section("Progress") {
                    Text(job.message).textSelection(.enabled)
                    if job.active {ProgressView(value:job.progress)}
                    if job.canCancel {Button("Cancel",role:.destructive){Task{await model.perform(["op":"cancel_job"])}}}
                    if !job.log.isEmpty {DisclosureGroup("Details"){Text(job.log).font(.caption.monospaced()).textSelection(.enabled)}}
                }
            }
        }.formStyle(.grouped).scrollContentBackground(.hidden)
        .onAppear {if let pid=model.state?.connected?.pid ?? model.draft?.document.pid {target=pid}}
        .confirmationDialog("Install firmware on \(selectedTarget.name)?",isPresented:$confirmFlash,titleVisibility:.visible) {
            Button("Start Flashing",role:.destructive){if let firmware {Task{await model.perform(["op":"flash","path":firmware.path,"model":selectedTarget.model,"pid":target])}}}
        } message:{Text("This replaces the keyboard’s firmware. Your saved layout stays on this Mac. You can cancel while waiting for boot mode.")}
    }
    private func chooseFile() {
        let panel=NSOpenPanel();panel.allowsMultipleSelection=false
        panel.allowedContentTypes=[UTType(filenameExtension:"bin") ?? .data,UTType(filenameExtension:"hex") ?? .data,UTType(filenameExtension:"dfu") ?? .data]
        if panel.runModal() == .OK {firmware=panel.url}
    }
}
