import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct KeyboardTarget:Identifiable,Hashable {
    let model:String,pid:Int,name:String
    var id:Int {pid}
    static let all:[KeyboardTarget] = [
        .init(model:"voyager",pid:0x1977,name:"Voyager Classic"),.init(model:"wireless_voyager",pid:0x1978,name:"Wireless Voyager"),
        .init(model:"moonlander",pid:0x1969,name:"Moonlander · Rev A"),.init(model:"moonlander",pid:0x1972,name:"Moonlander · Rev B"),
        .init(model:"ergodox",pid:0x4974,name:"ErgoDox EZ · Original Teensy"),.init(model:"ergodox",pid:0x4975,name:"ErgoDox EZ Shine · Teensy"),.init(model:"ergodox",pid:0x4976,name:"ErgoDox EZ Glow · Teensy"),
        .init(model:"ergodox",pid:0x2030,name:"ErgoDox EZ · STM32"),.init(model:"ergodox",pid:0x2020,name:"ErgoDox EZ Shine · STM32"),.init(model:"ergodox",pid:0x2010,name:"ErgoDox EZ Glow · STM32"),
        .init(model:"planck",pid:0xc6ce,name:"Planck EZ · Standard"),.init(model:"planck",pid:0xc6cf,name:"Planck EZ · Glow")]
}

struct LayoutEditorView:View {
    @ObservedObject var model:ServiceModel
    @ObservedObject private var account:OryxAccount
    @State private var layer=0
    @State private var tab="Layout"
    @State private var settingsGroup="Lighting"
    @State private var navigatorSide="right"
    @State private var key:Int?
    @State private var remoteRevision:String?
    @State private var checkingUpdates=false
    @State private var title=""
    @State private var layerTitle=""
    @State private var identity="default/latest"
    @State private var target=0x1977
    @State private var pending:[String:Any]?
    @State private var replace=false
    @State private var renameLayer=false
    @State private var renameLayout=false
    @State private var deletingLayer:Int?
    @State private var showImport=false
    @State private var showLibrary=false
    @State private var layerColor=Theme.apricot
    @State private var showLayerColor=false
    @State private var transfer:KeyTransfer?
    @State private var keyIDs:[Int:Int]=[:]
    @State private var lastSwap:KeyTransfer?
    @State private var confirmBuiltFlash=false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private var selectedTarget:KeyboardTarget {KeyboardTarget.all.first{$0.pid==target} ?? KeyboardTarget.all[0]}
    private var disabled:Bool {model.busy || !model.running || model.jobActive}
    private var needsServiceUpdate:Bool {model.running && (model.reply?.workbench?.oryxSync != true || model.reply?.workbench?.wireless != true)}
    private var layers:[KeyboardLayer] {model.draft?.document.layout.layers ?? []}
    private var flashBluetoothDevice:Keyboard? {guard let connected=model.state?.connected,connected.model==model.reply?.workbench?.preparedFirmware?.model,connected.transport=="bluetooth" else{return nil};return connected}
    private var transferHighlights:Set<Int> {if let transfer,transfer.layer==layer{return [transfer.index]};return []}
    init(model:ServiceModel,initialSettingsGroup:String? = nil,initialNavigatorSide:String = "right") {
        self.model=model;self.account=model.oryxAccount
        self._settingsGroup=State(initialValue:initialSettingsGroup ?? "Lighting")
        self._navigatorSide=State(initialValue:initialNavigatorSide)
        self._tab=State(initialValue:initialSettingsGroup == nil ? "Layout":"Settings")
    }

    var body:some View {
        VStack(spacing:0) {
            header
            if let draft=model.draft {
                Picker("Studio workspace",selection:$tab) {
                    Label("Layout",systemImage:"keyboard").tag("Layout")
                    Label("Combos",systemImage:"square.on.square").tag("Combos")
                    Label("Settings",systemImage:"slider.horizontal.3").tag("Settings")
                }.pickerStyle(.segmented).labelsHidden().fixedSize()
                    .frame(maxWidth:.infinity,alignment:.leading).padding(.horizontal,20).padding(.bottom,12)
                Divider()
                GeometryReader {proxy in
                    if tab=="Settings" {DraftSettingsView(draft:draft,initialGroup:settingsGroup,initialNavigatorSide:navigatorSide,send:send)}
                    else if tab=="Layout" {
                        ScrollView {
                            VStack(spacing:0) {
                                layerBar(draft).padding(.horizontal,20).padding(.vertical,12)
                                keyTools.padding(.horizontal,20).padding(.bottom,12)
                                keyboard(draft).padding(.horizontal,20).padding(.bottom,18)
                                Divider()
                                keyInspector(draft,compact:proxy.size.width<650).padding(20)
                            }
                        }
                    } else {
                        ScrollView {
                            VStack(alignment:.leading,spacing:20) {
                                ComboStudioView(draft:draft){request in lastSwap=nil;await model.perform(request);return model.error}
                                buildNotice(draft)
                            }.padding(24)
                        }
                    }
                }
            } else {
                ContentUnavailableView {Label("Make room for your next idea.",systemImage:"keyboard")} description:{Text("Start with your keyboard, an Oryx layout, or a blank canvas.")} actions:{Button("Import from Oryx"){showImport=true}.buttonStyle(.borderedProminent)}
            }
        }.disabled(disabled)
        .safeAreaInset(edge:.bottom,spacing:0){if model.draft != nil {buildBar}}
        .overlayPreferenceValue(StudioTooltipPreference.self){StudioTooltipOverlay(items:$0)}
        .task {if model.draft==nil {await model.perform(["op":"editor_snapshot"])};syncTitles();if key==nil{key=firstKey};await account.restore()}
        .onChange(of:layer){_,_ in keyIDs=[:];syncTitles();showLayerColor=false}
        .onChange(of:tab){_,_ in transfer=nil}
        .onChange(of:model.draft?.document.layout.identity){_,_ in layer=0;key=firstKey;remoteRevision=nil;syncTitles()}
        .onChange(of:layers.count){_,count in if layer>=count {layer=max(0,count-1)};syncTitles()}
        .sheet(isPresented:$showImport){importSheet}
        .sheet(isPresented:$showLibrary) {OryxLibraryView(account:account){layout in
            let match=KeyboardTarget.all.first{target in target.model==layout.geometry.replacingOccurrences(of:"-",with:"_") || target.model=="ergodox" && layout.geometry.hasPrefix("ergodox") || target.model=="planck" && layout.geometry.hasPrefix("planck")}
            guard let match else {model.error="This layout’s keyboard is not supported yet.";return}
            let pid=model.state?.connected?.model==match.model ? model.state!.connected!.pid:match.pid
            var request:[String:Any] = ["op":"import_oryx","model":match.model,"pid":pid,"identity":"\(layout.hashId)/latest"]
            if let token=account.token {request["token"]=token};stageImport(request)
        }}
        .confirmationDialog("Replace this Mac’s saved draft?",isPresented:$replace,titleVisibility:.visible) {
            Button("Export Current Draft…",action:exportFile)
            Button("Replace Draft",role:.destructive){if let pending {send(pending);self.pending=nil;key=nil;layer=0}}
        } message:{Text("Importing replaces the local draft. Export it first to keep another copy.")}
        .confirmationDialog("Delete \(layers[safe:deletingLayer ?? -1]?.name ?? "layer")?",isPresented:Binding(get:{deletingLayer != nil},set:{if !$0 {deletingLayer=nil}}),titleVisibility:.visible,presenting:deletingLayer) {index in
            Button("Delete Layer",role:.destructive){Task{await deleteLayer(index)}}
        } message:{_ in Text("This removes its keys, lighting, and combos from the local draft. References from other layers must be changed first. You can undo this edit.")}
        .confirmationDialog("Flash the downloaded firmware?",isPresented:$confirmBuiltFlash,titleVisibility:.visible) {
            Button("Start Flashing",role:.destructive){if let firmware=model.reply?.workbench?.preparedFirmware {var request:[String:Any] = ["op":"flash","path":firmware.path,"model":firmware.model,"pid":firmware.pid];if let device=flashBluetoothDevice {request["transport"]="bluetooth";request["device"]=device.bluetoothID};Task{await model.perform(request)}}}
        } message:{Text(flashBluetoothDevice == nil ? "Connect the matching keyboard by USB and press its physical reset button to enter boot mode. Keep it connected until flashing finishes.":"The connected Wireless Voyager will update over Bluetooth. Keep the Mac awake and both halves powered on until the update finishes. This cannot be cancelled once started.")}
    }
    private var buildBar:some View {
        VStack(alignment:.leading,spacing:10) {
            if let job=model.reply?.workbench?.job,!job.active,["failed","cancelled"].contains(job.phase) {
                Label(job.message,systemImage:"exclamationmark.triangle").font(.callout).foregroundStyle(job.phase=="failed" ? Color.red:Color.secondary).textSelection(.enabled)
            }
            if let issue=model.draft?.oryxIssue {DisclosureGroup("Changes needed for an Oryx build"){Text(issue).font(.callout).textSelection(.enabled)}}
            HStack(spacing:14) {
                VStack(alignment:.leading,spacing:4) {
                    if let job=model.reply?.workbench?.job,job.active {
                        Text(job.message).font(.callout)
                    } else if !needsServiceUpdate,let firmware=model.reply?.workbench?.preparedFirmware {
                        Label("Firmware ready",systemImage:"checkmark.circle").font(.callout.weight(.medium))
                        Link("View build in Oryx",destination:URL(string:"https://configure.zsa.io/\(model.draft?.document.model=="ergodox" ? "ergodox-ez":model.draft?.document.model=="planck" ? "planck-ez":(model.draft?.document.model ?? "voyager").replacingOccurrences(of:"_",with:"-"))/layouts/\(firmware.layoutID)/\(firmware.revision)/0")!).font(.caption)
                    } else {
                        Label(model.busy ? "Updating…":"Saved locally",systemImage:model.busy ? "arrow.triangle.2.circlepath":"checkmark.circle").font(.callout.weight(.medium))
                        Text(needsServiceUpdate ? "Restart the background service to use the updated keyboard support.":account.name != nil ? "Build syncs changes to your Oryx layout. Flash to update the keyboard.":"Connect Oryx to build and update the keyboard.")
                            .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                    }
                }.frame(maxWidth:.infinity,alignment:.leading)
                if let job=model.reply?.workbench?.job,job.active {
                    ProgressView().controlSize(.small)
                    if job.canCancel {Button("Cancel"){Task{await model.perform(["op":"cancel_job"])}}.disabled(model.busy)}
                } else if needsServiceUpdate {
                    Button("Restart Service"){Task{await model.restart()}}.buttonStyle(.borderedProminent).tint(Theme.actionFill).disabled(model.busy)
                } else if model.reply?.workbench?.preparedFirmware != nil {
                    Button(flashBluetoothDevice == nil ? "Flash…":"Flash over Bluetooth…"){confirmBuiltFlash=true}.buttonStyle(.borderedProminent).tint(Theme.actionFill).disabled(!model.running || model.busy || model.reply?.workbench?.flashing != true || model.state?.connecting==true || model.reply?.workbench?.preparedFirmware?.model=="wireless_voyager" && model.reply?.workbench?.wireless != true)
                } else if account.name != nil && !account.needsOTP {
                    Button("Build on Oryx"){if let token=account.token {Task{await model.perform(["op":"build_oryx","token":token])}}}.buttonStyle(.borderedProminent).tint(Theme.actionFill).disabled(!model.running || model.busy || model.draft?.oryxIssue != nil)
                } else {Button("Connect Oryx…"){showLibrary=true}.buttonStyle(.borderedProminent).tint(Theme.actionFill).disabled(account.busy)}
            }
        }.padding(.horizontal,20).padding(.vertical,14).background(Theme.canvas).overlay(alignment:.top){Divider()}
    }
    private func keyInspector(_ draft:EditorDocument,compact:Bool)->some View {
        VStack(alignment:.leading,spacing:18) {
            if let key,let result=draft.bindings[safe:layer]?[safe:key] {
                if let error=result.error {Label(error,systemImage:"exclamationmark.triangle").font(.callout)}
                KeyEditorPanel(keyNumber:key+1,initialBinding:result.binding ?? EditableBinding(),initialLabel:layers[safe:layer]?.keys[safe:key]?.customLabel ?? "",catalog:draft.catalog ?? [],layers:layers,compact:compact,inheritedKey:draft.document.layout.displayKey(layer:layer,index:key).inherited ? draft.document.layout.displayKey(layer:layer,index:key).key:nil,save:{binding,label in
                    await saveKey(binding,label:label,layer:layer,index:key)
                },keyColor:layers[safe:layer]?.keys[safe:key]?.glowColor,saveAppearance:{label,color in
                    lastSwap=nil
                    await model.perform(["op":"set_key_appearance","layer":layer,"index":key,"label":label,"color":color as Any? ?? NSNull()])
                    return model.error
                }).id("\(layer):\(key)")
            }
            buildNotice(draft)
        }
    }
    @ViewBuilder private func buildNotice(_ draft:EditorDocument)->some View {
        if !draft.document.layout.identity.hasPrefix("local/") && draft.document.layout.config==nil {
            Button("Restore Original Oryx Settings") {var request:[String:Any] = ["op":"restore_oryx_settings"];if let token=account.token{request["token"]=token};send(request)}
        }
    }
    private var header:some View {
        HStack(spacing:12) {
            VStack(alignment:.leading,spacing:4) {
                HStack(spacing:8){Text(model.draft?.document.layout.title ?? "Layout Studio").font(.system(size:22,weight:.semibold,design:.rounded)).lineLimit(1);if model.draft != nil {Button{renameLayout=true}label:{Image(systemName:"pencil")}.buttonStyle(.borderless).help("Rename layout").accessibilityLabel("Rename layout")}}
                Text(model.draft == nil ? "Your keyboard, your way.":"Local draft · \(KeyboardTarget.all.first{$0.pid==model.draft?.document.pid}?.name ?? "Keyboard")").font(.caption).foregroundStyle(.secondary)
            }
            Spacer(minLength:8)
            Button {undoEdit()} label:{Image(systemName:"arrow.uturn.backward")}.buttonStyle(.borderless).disabled(model.draft?.canUndo != true).help("Undo last local edit").accessibilityLabel("Undo last local edit")
            if let remoteRevision {Image(systemName:remoteRevision==oryxIdentity?.1 ? "checkmark.icloud":"arrow.down.circle").foregroundStyle(Theme.action).help(remoteRevision==oryxIdentity?.1 ? "Based on the latest Oryx revision":"A new Oryx revision is available")}
            Menu {
                Button("Account Library…"){showLibrary=true}
                Button("Import Oryx URL…"){showImport=true}
                if let draft=model.draft,let parts=oryxIdentity {
                    Divider()
                    Button("Check for Updates"){Task{await checkUpdates(draft,layout:parts.0)}}
                    if let remoteRevision,remoteRevision != parts.1 {Button("Import New Revision"){pullLatest(draft,layout:parts.0)}}
                    Link("View in Oryx",destination:URL(string:"https://configure.zsa.io/\(draft.document.model=="ergodox" ? "ergodox-ez":draft.document.model=="planck" ? "planck-ez":draft.document.model)/layouts/\(parts.0)/\(parts.1)/0")!)
                }
            } label:{Label("Oryx",systemImage:"cloud").foregroundStyle(Theme.action)}.menuStyle(.borderlessButton).fixedSize().disabled(checkingUpdates)
            Menu {
                Button("Open Saved Layout…",action:importFile)
                if let device=model.state?.connected,let identity=model.state?.firmware,!identity.isEmpty {Button("Copy Connected Keyboard"){stageImport(["op":"import_oryx","model":device.model,"pid":device.pid,"identity":identity])}}
                Button("New Blank Layout"){stageImport(["op":"new_draft","model":selectedTarget.model,"pid":target])}
                if model.draft != nil {Divider();Button("Export Layout…",action:exportFile)}
            } label:{Image(systemName:"ellipsis.circle").font(.title3).foregroundStyle(Theme.action)}.menuStyle(.borderlessButton).fixedSize().help("Open, import, or export a layout")
        }.padding(.horizontal,20).padding(.vertical,18)
        .popover(isPresented:$renameLayout){VStack(alignment:.leading,spacing:14){Text("Layout name").font(.headline);TextField("Name",text:$title).textFieldStyle(.roundedBorder).onSubmit{renameLayout=false;send(["op":"rename_draft","title":title])};Button("Rename"){renameLayout=false;send(["op":"rename_draft","title":title])}}.padding(20).frame(width:300)}
    }
    private func layerBar(_ draft:EditorDocument)->some View {
        HStack(spacing:10) {
            LayerStrip(layers:layers,selection:layer,enabled:!disabled,reduceMotion:reduceMotion,select:{layer=$0},rename:beginRenamingLayer,delete:{deletingLayer=$0},move:moveLayer).frame(height:36)
            Menu {
                Button("Rename This Layer…"){beginRenamingLayer(layer)}
                Button("Move Layer Left"){Task{_ = await moveLayer(layer,layer-1)}}.disabled(layer==0)
                Button("Move Layer Right"){Task{_ = await moveLayer(layer,layer+1)}}.disabled(layer==layers.count-1)
                Divider()
                Button("Add Empty Layer"){send(["op":"add_layer","duplicate":NSNull()])}.disabled(layers.count>=32)
                Button("Duplicate This Layer"){send(["op":"add_layer","duplicate":layer])}.disabled(layers.count>=32)
                Divider();Button("Delete This Layer…",role:.destructive){deletingLayer=layer}.disabled(layers.count<=1)
            } label:{Image(systemName:"plus.circle").foregroundStyle(Theme.action)}.menuStyle(.borderlessButton).fixedSize().help("Manage layers").accessibilityLabel("Manage layers")
        }.popover(isPresented:$renameLayer){LayerNameEditor(name:layerTitle,cancel:{renameLayer=false},save:{name in renameLayer=false;send(["op":"rename_layer","layer":layer,"title":name])})}
    }
    private func beginRenamingLayer(_ index:Int) {layer=index;layerTitle=layers[safe:index]?.title ?? "";renameLayer=true}
    private func moveLayer(_ from:Int,_ to:Int) async -> [KeyboardLayer]? {
        guard from != to else{return layers}
        let selected=layer
        lastSwap=nil;transfer=nil;keyIDs=[:]
        await model.perform(["op":"move_layer","from":from,"to":to])
        guard model.error==nil else{return nil}
        layer=Self.movedSelection(selected,from:from,to:to)
        syncTitles()
        return layers
    }
    static func movedSelection(_ selection:Int,from:Int,to:Int)->Int {
        if selection==from {return to}
        if from<to && selection>from && selection<=to {return selection-1}
        if from>to && selection>=to && selection<from {return selection+1}
        return selection
    }
    private func deleteLayer(_ index:Int) async {
        deletingLayer=nil;lastSwap=nil;transfer=nil;keyIDs=[:]
        let selected=layer
        await model.perform(["op":"remove_layer","layer":index])
        if model.error==nil {layer=selected>index ? selected-1:min(selected,layers.count-1);syncTitles()}
    }
    private func keyboard(_ draft:EditorDocument)->some View {
        KeyboardCanvas(state:draft.keyboard,layer:layer,showLighting:true,highlightedKeys:transferHighlights,keyIDs:keyIDs,openNavigator:configureNavigator,navigatorModel:model,selection:Binding(get:{transfer==nil ? key:nil},set:{if let value=$0 {selectKey(value)}})).padding(8)
    }
    private func configureNavigator(_ side:String) {navigatorSide=side;settingsGroup="Navigator";tab="Settings"}
    private var keyTools:some View {
        VStack(alignment:.leading,spacing:8) {
            HStack(spacing:4) {
                Button {if let key {transfer=KeyTransfer(layer:layer,index:key,swap:false)}} label:{StudioToolIcon(symbol:"doc.on.doc",active:transfer?.swap==false)}
                    .disabled(key==nil).studioTooltip("Copy key","Copy the selected key to another position.")
                Button {if let key {transfer=KeyTransfer(layer:layer,index:key,swap:true)}} label:{StudioToolIcon(symbol:"arrow.left.arrow.right",active:transfer?.swap==true)}
                    .disabled(key==nil).studioTooltip("Swap keys","Choose another key to swap their definitions.")
                Divider().frame(height:18).padding(.horizontal,6)
                layerColorButton
                Spacer()
                if transfer != nil {Button("Cancel"){transfer=nil}}
            }.buttonStyle(.plain).foregroundStyle(Theme.action)
            if let transfer {Text("\(transfer.swap ? "Swap":"Copy") Key \(transfer.index+1) from \(layers[safe:transfer.layer]?.name ?? "layer") · Choose a destination key.").font(.caption).foregroundStyle(.secondary)}
        }
    }
    private func selectKey(_ destination:Int) {
        guard let source=transfer else {key=destination;return}
        guard source.layer != layer || source.index != destination else{return}
        let destinationLayer=layer
        Task {
            await model.perform(["op":"transfer_key","source_layer":source.layer,"source_index":source.index,"target_layer":destinationLayer,"target_index":destination,"swap":source.swap])
            if model.error==nil {
                if source.swap && source.layer==destinationLayer {
                    withAnimation(reduceMotion ? nil:.easeOut(duration:0.3)) {swapIdentities(source.index,destination)}
                    lastSwap=KeyTransfer(layer:source.layer,index:source.index,swap:true,target:destination)
                } else {lastSwap=nil}
                transfer=nil;key=destination
            }
        }
    }
    private func swapIdentities(_ a:Int,_ b:Int) {let first=keyIDs[a] ?? a;keyIDs[a]=keyIDs[b] ?? b;keyIDs[b]=first}
    private func undoEdit() {
        Task {
            await model.perform(["op":"undo_edit"])
            if model.error==nil,let swap=lastSwap,swap.layer==layer,let target=swap.target {withAnimation(reduceMotion ? nil:.easeOut(duration:0.3)){swapIdentities(swap.index,target)}}
            lastSwap=nil;transfer=nil
        }
    }
    private var layerColorButton:some View {
        Button {syncTitles();showLayerColor=true} label:{
            StudioToolIcon(symbol:"lightbulb",badge:layers[safe:layer]?.color.map(Theme.color) ?? Color.secondary.opacity(0.4))
        }.studioTooltip("Layer lighting","Set this layer’s default key color.")
        .popover(isPresented:$showLayerColor) {
            VStack(alignment:.leading,spacing:16) {
                Text("\(layers[safe:layer]?.name ?? "Layer") lighting").font(.headline)
                InlineColorPicker("Layer color",selection:$layerColor)
                Text("Individual key colors override this color.").font(.callout).foregroundStyle(.secondary)
                HStack {
                    Button("Clear Color"){showLayerColor=false;send(["op":"set_lighting","layer":layer,"index":NSNull(),"color":NSNull()])}.disabled(layers[safe:layer]?.color==nil)
                    Spacer()
                    Button("Apply to Layer"){showLayerColor=false;send(["op":"set_lighting","layer":layer,"index":NSNull(),"color":Theme.hex(layerColor)])}.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white)
                }
            }.padding(20).frame(width:320).foregroundStyle(.primary)
        }
    }
    private var importSheet:some View {
        VStack(alignment:.leading,spacing:18) {
            Text("Bring a layout from Oryx.").font(.title2.bold())
            Picker("Keyboard",selection:$target){ForEach(KeyboardTarget.all){Text($0.name).tag($0.pid)}}
            TextField("Oryx URL or layout/revision",text:$identity).textFieldStyle(.roundedBorder).onSubmit{importOryx()}
            Text("Import a published layout, or connect to Oryx Library for your account’s layouts.").foregroundStyle(.secondary)
            HStack {Button("Cancel"){showImport=false};Spacer();Button("Import",action:importOryx).buttonStyle(.borderedProminent)}
        }.padding(24).frame(width:480).tint(Theme.action)
    }
    private func send(_ request:[String:Any]) {lastSwap=nil;Task {await model.perform(request);syncTitles();if key==nil{key=firstKey}}}
    private func stageImport(_ request:[String:Any]) {if model.draft==nil {send(request)}else{pending=request;replace=true}}
    private func syncTitles() {title=model.draft?.document.layout.title ?? "";layerTitle=layers[safe:layer]?.name ?? "";layerColor=Theme.color(layers[safe:layer]?.color ?? "#FFAE64")}
    private var oryxIdentity:(String,String)? {guard let identity=model.draft?.document.layout.identity else{return nil};let p=identity.split(separator:"/");return p.count==2 && p[0] != "local" ? (String(p[0]),String(p[1])):nil}
    private func checkUpdates(_ draft:EditorDocument,layout:String) async {
        checkingUpdates=true;defer{checkingUpdates=false}
        do {remoteRevision=try await account.latestRevision(layout:layout,geometry:draft.document.model=="ergodox" ? "ergodox-ez":draft.document.model=="planck" ? "planck-ez":draft.document.model)}catch{model.error=error.localizedDescription}
    }
    private func pullLatest(_ draft:EditorDocument,layout:String){var request:[String:Any] = ["op":"import_oryx","model":draft.document.model,"pid":draft.document.pid,"identity":"\(layout)/latest"];if let token=account.token{request["token"]=token};stageImport(request)}
    private var firstKey:Int? {layers[safe:layer]?.keys.firstIndex{!$0.label.isEmpty} ?? layers[safe:layer]?.keys.indices.first}
    private func saveKey(_ binding:EditableBinding,label:String,layer:Int,index:Int) async -> String? {
        lastSwap=nil
        do {let value=try JSONSerialization.jsonObject(with:JSONEncoder().encode(binding));await model.perform(["op":"set_key","layer":layer,"index":index,"binding":value,"label":label]);return model.error}
        catch {model.error=error.localizedDescription};return model.error
    }
    private func importOryx() {
        var value=identity.trimmingCharacters(in:.whitespacesAndNewlines)
        if let url=URL(string:value),url.scheme != nil {
            guard url.host=="configure.zsa.io",let i=url.pathComponents.firstIndex(of:"layouts"),url.pathComponents.count>i+1 else{model.error="Use a configure.zsa.io layout URL or layout/revision identifier.";return}
            let parts=url.pathComponents;value="\(parts[i+1])/\(parts.count>i+2 ? parts[i+2]:"latest")"
        }
        showImport=false
        var request:[String:Any] = ["op":"import_oryx","model":selectedTarget.model,"pid":target,"identity":value]
        if let token=account.token {request["token"]=token};stageImport(request)
    }
    private func importFile(){let panel=NSOpenPanel();panel.allowedContentTypes=[.json];panel.allowsMultipleSelection=false;if panel.runModal() == .OK,let url=panel.url {stageImport(["op":"import_draft","path":url.path])}}
    private func exportFile(){let panel=NSSavePanel();panel.allowedContentTypes=[.json];panel.nameFieldStringValue="KeyGuru Layout.json";if panel.runModal() == .OK,let url=panel.url {send(["op":"export_draft","path":url.path])}}
}
private struct KeyTransfer {let layer:Int,index:Int,swap:Bool;var target:Int? = nil}

private struct LayerNameEditor:View {
    @State var name:String
    let cancel:()->Void
    let save:(String)->Void
    @FocusState private var focused:Bool
    private var valid:Bool {name.utf8.count<=200}
    var body:some View {
        VStack(alignment:.leading,spacing:14) {
            Text("Layer name").font(.headline)
            TextField("Name",text:$name).textFieldStyle(.roundedBorder).focused($focused).onSubmit{if valid {save(name)}}
            if !valid {Text("Use a shorter layer name.").font(.caption).foregroundStyle(.red)}
            HStack {Button("Cancel",action:cancel).keyboardShortcut(.cancelAction);Spacer();Button("Rename"){save(name)}.keyboardShortcut(.defaultAction).disabled(!valid)}
        }.padding(20).frame(width:280).onAppear{focused=true}
    }
}

extension Collection {
    subscript(safe index:Index)->Element? {indices.contains(index) ? self[index]:nil}
}

