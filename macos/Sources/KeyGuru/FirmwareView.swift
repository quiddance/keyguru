import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct FirmwareView:View {
    @ObservedObject var model:ServiceModel
    @State private var target=0x1977
    @State private var firmware:URL?
    @State private var confirmFlash=false
    @State private var transport="usb"
    @State private var device=""
    private var selectedTarget:KeyboardTarget {KeyboardTarget.all.first{$0.pid==target} ?? KeyboardTarget.all[0]}
    private var active:Bool {model.jobActive}
    private var supported:Bool {model.reply?.workbench?.flashing ?? model.reply?.workbench?.localBuilds ?? false}
    private var wireless:Bool {selectedTarget.model=="wireless_voyager"}
    private var bluetoothDevices:[Keyboard] {model.state?.devices.filter{$0.model==selectedTarget.model && $0.transport=="bluetooth"} ?? []}
    private var routeReady:Bool {transport=="usb" || model.state?.config.bluetoothEnabled==true && bluetoothDevices.contains{$0.bluetoothID==device}}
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
                if wireless {
                    Picker("Connection",selection:$transport){Text("USB").tag("usb");Text("Bluetooth").tag("bluetooth")}.pickerStyle(.segmented)
                    if transport=="bluetooth" {
                        Picker("Keyboard",selection:$device){Text("Choose a Bluetooth keyboard").tag("");ForEach(bluetoothDevices){Text($0.name).tag($0.bluetoothID ?? "")}}
                        Text("Pair the keyboard in macOS Bluetooth settings and enable discovery in Service. Keep the Mac awake and both halves powered on throughout the update.").font(.callout).foregroundStyle(.secondary)
                    }
                    Text("BIN updates the keyboard layout. ZSAB updates the radio firmware on both halves and requires at least 30% battery. Use files supplied by ZSA for this model.").font(.callout).foregroundStyle(.secondary)
                    if model.reply?.workbench?.wireless != true {Text("Restart the background service to enable Wireless Voyager support.").foregroundStyle(.secondary)}
                }
                HStack {
                    VStack(alignment:.leading,spacing:4) {
                        Text(firmware?.lastPathComponent ?? "No firmware selected")
                        if let firmware {Text(firmware.deletingLastPathComponent().path).font(.caption).foregroundStyle(.secondary).textSelection(.enabled)}
                    }
                    Spacer()
                    Button("Choose Firmware…",action:chooseFile)
                }
                Button("Flash Keyboard…"){confirmFlash=true}.buttonStyle(.borderedProminent).tint(Theme.actionFill).disabled(firmware==nil || !supported || !model.running || model.busy || !routeReady || model.state?.connecting==true || wireless && model.reply?.workbench?.wireless != true)
                if transport=="usb" {Text("Connect the keyboard and put it into boot mode with its physical reset button. Keep it connected until flashing finishes.").font(.callout).foregroundStyle(.secondary)}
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
        .onAppear {if let keyboard=model.state?.connected {target=keyboard.pid;transport=keyboard.transport ?? "usb";device=keyboard.bluetoothID ?? ""}else if let pid=model.draft?.document.pid {target=pid}}
        .onChange(of:target){_,_ in
            if let keyboard=model.state?.connected,keyboard.pid==target {transport=keyboard.transport ?? "usb";device=keyboard.bluetoothID ?? ""}
            else {transport="usb";device=""}
            firmware=nil
        }
        .confirmationDialog("Install firmware on \(selectedTarget.name)?",isPresented:$confirmFlash,titleVisibility:.visible) {
            Button("Start Flashing",role:.destructive){if let firmware {Task{await model.perform(["op":"flash","path":firmware.path,"model":selectedTarget.model,"pid":target,"transport":transport,"device":device.isEmpty ? NSNull():device as Any])}}}
        } message:{Text(transport=="bluetooth" || firmware?.pathExtension.lowercased()=="zsab" ? "This updates firmware over \(transport=="bluetooth" ? "Bluetooth":"USB"). Keep both halves powered on and the Mac awake until verification finishes. The update cannot be cancelled once started.":"This replaces the keyboard’s firmware. Your saved layout stays on this Mac. You can cancel while waiting for boot mode.")}
    }
    private func chooseFile() {
        let panel=NSOpenPanel();panel.allowsMultipleSelection=false
        panel.allowedContentTypes=(["bin","hex","dfu"]+(wireless ? ["zsab"]:[])).map{UTType(filenameExtension:$0) ?? .data}
        if panel.runModal() == .OK {firmware=panel.url}
    }
}
