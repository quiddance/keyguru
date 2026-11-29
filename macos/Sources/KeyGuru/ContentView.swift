import AppKit
import ServiceManagement
import SwiftUI

enum Page: String, CaseIterable, Identifiable {
    case keyboard = "Keyboard", editor = "Layout Studio", heatmap = "Heatmap", lighting = "Lighting", smartLayers = "Smart Layers", firmware = "Flash", service = "Service", acknowledgments = "Acknowledgments"
    var id: String { rawValue }
    var symbol: String { switch self {
        case .keyboard: "keyboard"; case .heatmap: "square.grid.3x3"; case .lighting: "lightbulb"; case .smartLayers: "app.connected.to.app.below.fill"; case .service: "gearshape.2"; case .acknowledgments: "heart.text.clipboard"
        case .editor: "square.and.pencil"; case .firmware: "arrow.down.to.line"
    } }
}

struct ContentView: View {
    @ObservedObject var model: ServiceModel
    @State private var page: Page? = .keyboard
    @State private var pin = false
    @State private var selectedKey: Int?
    @State private var selectedLayer: Int?
    @State private var keyboardTab = "Keys"
    @State private var studioSettingsGroup: String?
    @State private var studioNavigatorSide="right"
    @State private var color = Color.blue
    @State private var led = -1
    @State private var statusLed = 0
    @State private var statusOn = true
    @State private var ruleBundle = ""
    @State private var ruleLayer = 1

    init(model:ServiceModel,initialPage:Page = .keyboard) {
        self.model=model
        self._page=State(initialValue:initialPage)
    }

    var body: some View {
        NavigationSplitView {
            VStack(spacing:0) {
                HStack(spacing:10) {
                    BrandMark(size:44)
                    VStack(alignment:.leading,spacing:2) {
                        Text("KeyGuru").font(.system(size:18,weight:.semibold,design:.rounded))
                        Text("Make it your own.").font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer(minLength:0)
                }.padding(.horizontal,16).padding(.top,18).padding(.bottom,20)
                List(Page.allCases.filter{$0 != .acknowledgments}, selection:$page) { item in
                    Label(item.rawValue,systemImage:item.symbol).padding(.vertical,4).tag(item)
                }.listStyle(.sidebar).scrollContentBackground(.hidden)
            }
            .background(Theme.sidebar)
            .navigationSplitViewColumnWidth(min:190,ideal:220,max:260)
            .safeAreaInset(edge:.bottom) {
                VStack(alignment:.leading,spacing:16) {
                  HStack(spacing:8) {
                    Image(systemName:model.state?.paired == true ? "keyboard.fill" : "keyboard")
                    VStack(alignment:.leading,spacing:3) {
                        Text(model.state?.connected?.name ?? "No keyboard").font(.callout.weight(.medium))
                        Text(model.running ? "Service running" : "Service stopped").font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer(minLength:0)
                  }
                  Button {page = .acknowledgments} label:{Text("Acknowledgments").font(.caption)}
                      .buttonStyle(.plain).foregroundStyle(page == .acknowledgments ? Theme.action:Color.secondary)
                }.padding(16).frame(maxWidth:.infinity,alignment:.leading).background(Theme.sidebar)
            }
        } detail: {
            VStack(spacing:0) {
                if let error = model.error {
                    HStack(alignment:.top) {
                        Image(systemName:"exclamationmark.triangle.fill").foregroundStyle(.orange)
                        Text(error).textSelection(.enabled)
                        Spacer()
                        Button { model.error = nil } label: { Image(systemName:"xmark") }.buttonStyle(.plain).accessibilityLabel("Dismiss error")
                    }.padding(12).background(.orange.opacity(0.1))
                }
                if let error = model.state?.error {
                    Label(error,systemImage:"exclamationmark.triangle").font(.callout).frame(maxWidth:.infinity,alignment:.leading).padding(12).background(.orange.opacity(0.1))
                }
                if page == .acknowledgments { AcknowledgmentsView() }
                else if page == .editor { LayoutEditorView(model:model,initialSettingsGroup:studioSettingsGroup,initialNavigatorSide:studioNavigatorSide) }
                else if page == .firmware { FirmwareView(model:model) }
                else if page == .service { serviceView }
                else if model.state?.connected == nil { connectionView }
                else { detailView }
            }
            .navigationTitle(page?.rawValue ?? "Keyboard")
            .toolbar {
                ToolbarItem(id:"service-progress") {
                    if model.busy { ProgressView().controlSize(.small).accessibilityLabel("Working") }
                }
                ToolbarItem(id:"refresh-keyboard") {
                    Button { Task { await model.perform(["op":"refresh"]) } } label: {Label("Refresh",systemImage:"arrow.clockwise")}.disabled(!model.running || model.busy)
                }
                ToolbarItem(id:"keep-on-top") {
                    Toggle(isOn:$pin) { Label("Keep on Top",systemImage:"pin") }.toggleStyle(.button).accessibilityLabel("Keep on Top").help("Keep this window above other windows")
                }
            }
            .background(WindowLevel(floating:pin).frame(width:0,height:0))
            .background(Theme.canvas)
        }
        .tint(Theme.action)
        .onAppear {model.liveUpdates=[.keyboard,.heatmap].contains(page)}
        .onChange(of:page){_,value in
            model.liveUpdates=[.keyboard,.heatmap].contains(value)
            if value != .editor {studioSettingsGroup=nil}
        }
        .onChange(of:model.state?.connected?.id) { _,_ in selectedKey = nil; selectedLayer = nil }
    }

    private var connectionView: some View {
        VStack(spacing:20) {
            ContentUnavailableView {
                BrandMark(size:116).padding(.bottom,12)
                Text(model.running ? "Your keyboard, at a glance." : "A little service. A lot of control.")
            } description: {
                Text(model.running ? "Connect your ZSA keyboard to see every layer, light, and key press come to life. Close Keymapp so KeyGuru can connect." : "Start the keyboard service to connect your ZSA keyboard. It can keep working when this window is closed.")
            } actions: {
                if !model.running {
                    Button("Start Service") { Task { await model.start() } }.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).disabled(model.busy)
                } else if let devices = model.state?.devices, !devices.isEmpty {
                    ForEach(devices) { device in
                        Button("Connect \(device.name) · \(device.connectionName)") { Task { await model.perform(["op":"connect","id":device.id]) } }.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).disabled(model.busy || model.state?.connecting==true)
                    }
                } else {
                    Button("Scan for Keyboards") { Task { await model.perform(["op":"refresh"]) } }.disabled(model.busy)
                }
                if model.running {
                    Toggle("Discover Bluetooth keyboards",isOn:configBinding(\.bluetoothEnabled)).toggleStyle(.switch).fixedSize().disabled(model.busy || model.reply?.workbench?.wireless != true)
                    if model.reply?.workbench?.wireless != true {Text("Restart the background service to enable Bluetooth support.").font(.callout).foregroundStyle(.secondary)}
                    if model.state?.config.bluetoothEnabled==true {
                        Link("Pair in Bluetooth Settings…",destination:URL(string:"x-apple.systempreferences:com.apple.Bluetooth")!)
                        Text("Wake your Wireless Voyager and pair it with this Mac before connecting.").font(.callout).foregroundStyle(.secondary)
                    }
                    if let error=model.state?.bluetoothError {Text(error).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)}
                }
                Link("Keyboard setup help",destination:URL(string:"https://www.zsa.io/keymapp")!)
            }
        }.frame(maxWidth:.infinity,maxHeight:.infinity)
    }

    @ViewBuilder private var detailView: some View {
        if let state = model.state {
            if !state.paired {
                ContentUnavailableView {
                    Label("Pairing with \(state.connected?.name ?? "your keyboard")",systemImage:"keyboard")
                } description: {
                    Text(state.connecting==true ? "Connecting over Bluetooth. Keep the keyboard awake and nearby.":"Waiting for the keyboard to finish its handshake. Close other keyboard tools, then retry if needed.")
                } actions: {
                    Button("Pair Again") { Task { await model.perform(["op":"pair"]) } }.disabled(model.busy || state.connecting==true)
                    Button("Disconnect") { Task { await model.perform(["op":"disconnect"]) } }.disabled(model.busy)
                }
            }
            else if page == .lighting { lightingView(state) }
            else if page == .smartLayers { smartView(state) }
            else if page == .keyboard {
                VStack(spacing:0) {
                    Picker("Keyboard view",selection:$keyboardTab) {
                        Label("Keys",systemImage:"keyboard").tag("Keys")
                        Label("Navigator",systemImage:"computermouse").tag("Navigator")
                    }.pickerStyle(.segmented).labelsHidden().frame(maxWidth:300).padding(.horizontal,28).padding(.vertical,14).frame(maxWidth:.infinity,alignment:.leading)
                    Divider()
                    if keyboardTab == "Navigator" {NavigatorView(model:model){openStudioSettings("Navigator")}}
                    else {liveView(state,heatmap:false)}
                }
            }
            else { liveView(state,heatmap:page == .heatmap) }
        }
    }

    private func liveView(_ state:KeyboardState,heatmap:Bool)->some View {
        ScrollView {
            VStack(alignment:.leading,spacing:24) {
                HStack(alignment:.top) {
                    VStack(alignment:.leading,spacing:5) {
                        Text(state.layout?.title ?? state.connected?.name ?? "Keyboard").font(.system(size:26,weight:.semibold,design:.rounded))
                        Text(state.layerKnown ? "\(state.connected?.connectionName ?? "USB") · Layer \(state.layer)" : "Connected · Waiting for layer report").foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button("Disconnect") { Task { await model.perform(["op":"disconnect"]) } }.disabled(model.busy)
                }
                if let batteries=state.batteries {BatteryStatus(batteries:batteries)}
                HStack {
                    Picker("View layer",selection:$selectedLayer) {
                        Text("Follow keyboard").tag(Int?.none)
                        if let layers = state.layout?.layers {
                            ForEach(layers) { Text("\($0.position) · \($0.name)").tag(Optional($0.position)) }
                        } else { ForEach(0..<32,id:\.self) { Text("Layer \($0)").tag(Optional($0)) } }
                    }.frame(maxWidth:320)
                    if let selectedLayer, selectedLayer != state.layer || !state.layerKnown {
                        Button("Activate Layer") { Task { await model.perform(["op":"set_layer","layer":selectedLayer]) } }.disabled(!state.paired || model.busy)
                    }
                    Spacer()
                }
                if heatmap {
                    Toggle("Count key presses this session",isOn:configBinding(\.heatmapEnabled)).disabled(model.busy)
                    Text("Counts stay in memory and are grouped by layer. Disabling this clears the counts; no typing history is saved.").font(.callout).foregroundStyle(.secondary)
                }
                if !state.layerKnown {
                    Text("Showing the base layer preview. Change layers once so your firmware can report the active layer; heatmap counting and Smart Layers begin after that report.").font(.callout).foregroundStyle(.secondary)
                }
                KeyboardCanvas(state:state,layer:selectedLayer ?? state.layer,heatmap:heatmap,openNavigator:{openStudioSettings("Navigator",navigatorSide:$0)},navigatorModel:model,selection:$selectedKey).padding(8)
                if let index = selectedKey, let position = state.geometry.indices.contains(index) ? state.geometry[index] : nil {
                    keyDetails(state,index:index,position:position)
                } else { Text("Select a key to inspect its tap and hold actions.").font(.callout).foregroundStyle(.secondary) }
                Divider()
                HStack {
                    if heatmap {
                        Button("Clear Counts",role:.destructive) { Task { await model.perform(["op":"reset_heatmap"]) } }.disabled(model.busy)
                    } else {
                        Button(state.layout == nil ? "Load Oryx Layout" : "Refresh Layout") { Task { await model.perform(["op":"load_layout"]) } }.disabled(model.busy || state.firmware.isEmpty)
                        if let url = layoutURL(state) { Link("Edit in Oryx",destination:url) }
                    }
                    Spacer()
                    Text("Protocol \(state.protocol.map(String.init) ?? "…")").font(.caption).foregroundStyle(.secondary)
                }
                if state.layout == nil { Text("Showing matrix positions. Load the Oryx layout to see key labels. Custom firmware without an Oryx identifier can still use this view.").font(.callout).foregroundStyle(.secondary) }
            }.padding(28)
        }
    }

    private func keyDetails(_ state:KeyboardState,index:Int,position:KeyPosition)->some View {
        let resolved=state.layout?.displayKey(layer:selectedLayer ?? state.layer,index:index)
        let key=resolved?.key
        return VStack(alignment:.leading,spacing:12) {
            if resolved?.inherited == true {Label("Inherited from the base layer",systemImage:"arrow.down.right").font(.caption).foregroundStyle(.secondary)}
            LazyVGrid(columns:[GridItem(.adaptive(minimum:140),alignment:.leading)],alignment:.leading,spacing:14) {
                ForEach(ActionStage.allCases){stage in
                    let original:[ActionStage:KeyAction?] = [.tap:key?.tap,.hold:key?.hold,.doubleTap:key?.doubleTap,.tapHold:key?.tapHold]
                    let action=key?.keyguru.map{KeyAction(code:$0[keyPath:stage.path],layer:nil,description:nil)} ?? original[stage] ?? nil
                    VStack(alignment:.leading,spacing:5) {Text(stage.title).font(.caption).foregroundStyle(.secondary);if key?.keyguru?.macros[stage.rawValue] != nil {Label("Sequence",systemImage:"list.number")}else if let action,action.code?.isEmpty == false {ActionLegend(action:action,fallback:action.label)}else{Text("None").foregroundStyle(.secondary)}}
                }
            }
            Text("Row \(position.row), column \(position.col)").font(.caption).foregroundStyle(.secondary)
        }
    }

    private func lightingView(_ state:KeyboardState)->some View {
        Form {
            Section {
                Text("Live lighting").font(.system(.title2,design:.rounded,weight:.semibold))
                Text("Control the connected keyboard now. These overrides don’t change your saved layout.").foregroundStyle(.secondary)
                Button("Edit Firmware Lighting…"){openStudioSettings("Lighting")}
            }
            Section("Key colors") {
                InlineColorPicker("Color",selection:$color).frame(maxWidth:380,alignment:.leading)
                Picker("Apply to",selection:$led) {
                    Text("All keys").tag(-1)
                    ForEach(0..<(state.connected?.model == "voyager" || state.connected?.model == "wireless_voyager" ? 52 : state.connected?.model == "moonlander" ? 72 : state.connected?.model == "planck" ? 47 : 76),id:\.self) { Text("LED \($0)").tag($0) }
                }
                HStack {
                    Button("Apply Color") {
                        guard let rgb = NSColor(color).usingColorSpace(.sRGB) else { return }
                        var request:[String:Any] = ["op":"set_rgb","red":Int((rgb.redComponent*255).rounded()),"green":Int((rgb.greenComponent*255).rounded()),"blue":Int((rgb.blueComponent*255).rounded()),"sustain":-1]
                        if led >= 0 { request["led"] = led }
                        Task { await model.perform(request) }
                    }.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white)
                    Button("Restore Firmware Colors") { Task { await model.perform(["op":"restore_rgb"]) } }
                }
                LabeledContent("Brightness") {
                    Button { Task { await model.perform(["op":"brightness","increase":false]) } } label: { Label("Decrease",systemImage:"sun.min") }
                    Button { Task { await model.perform(["op":"brightness","increase":true]) } } label: { Label("Increase",systemImage:"sun.max") }
                }
                Text("Temporary overrides stay in keyboard memory. Restoring returns control to your firmware. RGB control depends on the board’s firmware.").font(.callout).foregroundStyle(.secondary)
            }
            Section("Status lights") {
                Picker("Status LED",selection:$statusLed) { ForEach(0..<6,id:\.self){Text("LED \($0)").tag($0)} }
                Toggle("On",isOn:$statusOn)
                HStack {
                    Button("Apply Status Light") { Task { await model.perform(["op":"set_status_led","led":statusLed,"on":statusOn,"sustain":-1]) } }
                    Button("Restore Status Lights") { Task { await model.perform(["op":"restore_status"]) } }
                }
                Text("Only status LEDs present on the connected model are supported.").font(.callout).foregroundStyle(.secondary)
            }
        }.formStyle(.grouped).scrollContentBackground(.hidden).background(Theme.canvas).disabled(!state.paired || model.busy)
    }

    private func openStudioSettings(_ group:String,navigatorSide:String = "right") {studioSettingsGroup=group;studioNavigatorSide=navigatorSide;page = .editor}

    private func smartView(_ state:KeyboardState)->some View {
        Form {
            Section {
                Toggle("Switch layers with the active app",isOn:configBinding(\.smartLayersEnabled))
                Text("Rules run in the Rust service, including while KeyGuru is closed. The previous layer returns when you leave a matching app. Rules belong to this Oryx layout.").foregroundStyle(.secondary)
                if !state.layerKnown {Text("Waiting for the active layer. Change layers once on your keyboard before Smart Layers can run.").foregroundStyle(.secondary)}
                if let app = state.foregroundApp { LabeledContent("Active app",value:app).textSelection(.enabled) }
            }
            Section("Rules for this layout") {
                let rules = state.config.smartLayers.filter { $0.layout == state.layoutID }
                if rules.isEmpty { Text("No Smart Layers yet").foregroundStyle(.secondary) }
                ForEach(rules) { rule in
                    HStack {
                        Text(rule.bundleID); Spacer();Text("Layer \(rule.layer)").foregroundStyle(.secondary)
                        Button(role:.destructive) {Task{await model.setConfig{$0.smartLayers.removeAll{$0.id == rule.id}}}} label:{Image(systemName:"trash")}.accessibilityLabel("Remove rule for \(rule.bundleID)")
                    }
                }
                TextField("Application bundle ID",text:$ruleBundle,prompt:Text("com.apple.Terminal"))
                Button("Choose Application…") { chooseApp() }
                Stepper("Layer \(ruleLayer)",value:$ruleLayer,in:0...31)
                Button("Add Rule") {
                    guard let layout = state.layoutID else { return }
                    let rule = SmartRule(bundleID:ruleBundle.trimmingCharacters(in:.whitespacesAndNewlines),layout:layout,layer:ruleLayer)
                    Task { await model.setConfig { $0.smartLayers.removeAll{$0.id == rule.id};$0.smartLayers.append(rule) };if model.error == nil {ruleBundle = ""} }
                }.disabled(ruleBundle.trimmingCharacters(in:.whitespaces).isEmpty || state.layoutID == nil || model.busy)
                if state.layoutID == nil { Text("Smart Layers need firmware with an Oryx layout identifier.").foregroundStyle(.secondary) }
            }
        }.formStyle(.grouped).scrollContentBackground(.hidden).background(Theme.canvas).disabled(model.busy)
    }

    private var serviceView:some View {
        Form {
            Section("Keyboard service") {
                LabeledContent("Status",value:model.running ? "Running" : "Stopped")
                HStack {
                    Button(model.running ? "Stop Service" : "Start Service") {Task{if model.running{await model.stop()}else{await model.start()}}}
                    Button("Restart Service") {Task{await model.restart()}}.disabled(!model.running)
                }.disabled(model.busy || model.jobActive)
                Toggle("Keep running after quitting KeyGuru",isOn:Binding(get:{model.keepRunning || model.loginStatus == .enabled || model.loginStatus == .requiresApproval},set:{model.keepRunning=$0})).disabled(model.loginStatus == .enabled || model.loginStatus == .requiresApproval)
                if model.loginStatus == .enabled || model.loginStatus == .requiresApproval {Text("The login service keeps running after you quit. Turn off Start at login to change this.").foregroundStyle(.secondary)}
                Toggle("Start at login",isOn:Binding(get:{model.loginStatus == .enabled || model.loginStatus == .requiresApproval},set:{value in Task{await model.setLogin(value)}})).disabled(model.busy || model.jobActive)
                if model.jobActive {Text("The service is running a firmware job. Stop, restart and login changes are available when it finishes.").foregroundStyle(.secondary)}
                if model.loginStatus == .requiresApproval {
                    Button("Allow in System Settings…") { SMAppService.openSystemSettingsLoginItems() }
                    Text("macOS needs permission to run KeyGuru in the background.").foregroundStyle(.secondary)
                }
                Toggle("Connect to a keyboard automatically",isOn:configBinding(\.autoConnect)).disabled(!model.running || model.busy)
                Toggle("Discover Bluetooth keyboards",isOn:configBinding(\.bluetoothEnabled)).disabled(!model.running || model.busy || model.jobActive || model.reply?.workbench?.wireless != true)
                if model.running && model.reply?.workbench?.wireless != true {Text("Restart the background service to enable Bluetooth support.").font(.callout).foregroundStyle(.secondary)}
                Text("Bluetooth requires macOS permission. Pair your Wireless Voyager in Bluetooth Settings; the background service can reconnect while this app is closed.").font(.callout).foregroundStyle(.secondary)
                Link("Bluetooth Settings…",destination:URL(string:"x-apple.systempreferences:com.apple.Bluetooth")!)
                if let error=model.state?.bluetoothError {Text(error).foregroundStyle(.secondary)}
            }
            Section("ZSA API") {
                Toggle("Enable Keymapp-compatible API",isOn:configBinding(\.apiEnabled)).disabled(!model.running || model.busy)
                LabeledContent("Status",value:model.reply?.api?.running == true ? "Listening" : "Stopped")
                if let socket = model.reply?.api?.socket { Text(socket).font(.system(.caption,design:.monospaced)).textSelection(.enabled) }
                if let error = model.reply?.api?.error { Label(error,systemImage:"exclamationmark.triangle").foregroundStyle(.orange).textSelection(.enabled) }
                Text("Works with Kontroll and other ZSA API clients. Only your macOS user can access the local socket. Quit Keymapp before using its default API socket.").foregroundStyle(.secondary)
            }
            Section("Firmware updates") {
                Link("Update your keyboard on ZSA’s website",destination:URL(string:"https://www.zsa.io/flash")!)
                Text("Build edited layouts with Oryx in Layout Studio, or choose a firmware file in Flash.").foregroundStyle(.secondary)
            }
        }.formStyle(.grouped).scrollContentBackground(.hidden).background(Theme.canvas)
    }

    private func configBinding(_ key:WritableKeyPath<ServiceConfig,Bool>)->Binding<Bool> {
        Binding(get:{model.state?.config[keyPath:key] ?? false},set:{value in Task{await model.setConfig{$0[keyPath:key] = value}}})
    }
    private func chooseApp() {
        let panel = NSOpenPanel();panel.allowedContentTypes = [.application];panel.directoryURL = URL(fileURLWithPath:"/Applications");panel.canChooseDirectories = false
        if panel.runModal() == .OK, let url = panel.url, let id = Bundle(url:url)?.bundleIdentifier {ruleBundle = id}
    }
    private func layoutURL(_ state:KeyboardState)->URL? {
        guard let device = state.connected, let id = state.layoutID else { return nil }
        let geometry = device.model == "ergodox" ? "ergodox-ez" : device.model == "planck" ? "planck-ez" : device.model.replacingOccurrences(of:"_",with:"-")
        return URL(string:"https://configure.zsa.io/\(geometry)/layouts/\(id)/latest/0")
    }
}

private struct WindowLevel:NSViewRepresentable {
    let floating:Bool
    func makeNSView(context:Context)->NSView { NSView() }
    func updateNSView(_ view:NSView,context:Context) {
        DispatchQueue.main.async {view.window?.level = floating ? .floating : .normal}
    }
}
