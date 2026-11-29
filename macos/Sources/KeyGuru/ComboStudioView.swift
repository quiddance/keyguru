import SwiftUI

struct ComboStudioView:View {
    let draft:EditorDocument
    let send:([String:Any]) async -> String?
    @State private var editing:ComboSelection?
    @State private var removing:Int?
    @State private var error:String?
    private var combos:[JSONValue] {draft.document.layout.combos ?? []}
    var body:some View {
        VStack(alignment:.leading,spacing:20) {
            HStack {VStack(alignment:.leading,spacing:4){Text("Combos").font(.system(.title2,design:.rounded,weight:.semibold));Text("Manage combos for the whole layout. Each combo chooses its own layers.").foregroundStyle(.secondary)};Spacer();Button {editing=ComboSelection(index:nil,value:nil,code:"")} label:{Label("Add Combo",systemImage:"plus")}.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).disabled(combos.count>=128)}
            if let error {Text(error).foregroundStyle(.red)}
            if combos.isEmpty {ContentUnavailableView("Your first combo",systemImage:"square.on.square",description:Text("Choose two to eight keys, then choose what they send together."))}
            ForEach(combos.indices,id:\.self) {i in
                let combo=combos[i].object
                HStack(spacing:16) {
                    Image(systemName:"square.on.square").foregroundStyle(Theme.action)
                    VStack(alignment:.leading,spacing:6) {
                        Text(combo["name"]?.string.flatMap{$0.isEmpty ? nil:$0} ?? "Combo \(i+1)").font(.headline)
                        Text(summary(combo,index:i)).font(.callout).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button("Edit"){editing=ComboSelection(index:i,value:combos[i],code:draft.comboOutputs?[safe:i] ?? "")}
                    Button {removing=i} label:{Image(systemName:"trash")}.buttonStyle(.borderless).accessibilityLabel("Remove combo \(i+1)")
                }.padding(.vertical,14)
                Divider()
            }
        }
        .sheet(item:$editing){request in ComboEditor(draft:draft,initial:request.value,initialCode:request.code){value in await send(["op":"set_combo","index":request.index as Any? ?? NSNull(),"combo":value])}.id(request.id)}
        .confirmationDialog("Remove this combo?",isPresented:Binding(get:{removing != nil},set:{if !$0 {removing=nil}}),titleVisibility:.visible){Button("Remove Combo",role:.destructive){if let removing {Task{error=await send(["op":"remove_combo","index":removing]);self.removing=nil}}}}
    }
    private func summary(_ value:[String:JSONValue],index:Int)->String {
        let layer=value["layerIdx"]?.int ?? 0
        let keys=(value["keyIndices"]?.array ?? []).compactMap(\.int).map{(draft.document.layout.displayKey(layer:layer,index:$0).key?.label).flatMap{$0.isEmpty ? nil:$0} ?? "Key \($0+1)"}.joined(separator:" + ")
        let output=draft.comboOutputs?[safe:index] ?? "Custom action"
        return "\(draft.document.layout.layers[safe:layer]?.name ?? "Layer") · \(keys) → \(KeyAction(code:output,layer:nil,description:nil).accessibleLabel)"
    }
}
private struct ComboSelection:Identifiable {let index:Int?,value:JSONValue?,code:String;var id:String{index.map(String.init) ?? "new"}}

private struct ComboEditor:View {
    let draft:EditorDocument
    let initial:JSONValue?
    let initialCode:String
    let save:([String:Any]) async -> String?
    @State private var name=""
    @State private var layer=0
    @State private var keys:Set<Int>=[]
    @State private var allowed:Set<Int>=[]
    @State private var code=""
    @State private var choosing=false
    @State private var saving=false
    @State private var error:String?
    @Environment(\.dismiss) private var dismiss
    private var complexOutput:Bool {
        let trigger=initial?.object["trigger"]?.object ?? [:]
        return ["hold","doubleTap","tapHold"].contains{trigger[$0] != nil && trigger[$0] != .null} || (trigger["tap"]?.object["macro"] != nil && trigger["tap"]?.object["macro"] != .null)
    }
    var body:some View {
        VStack(alignment:.leading,spacing:16) {
            ScrollView {
                VStack(alignment:.leading,spacing:16) {
            HStack{Text(initial==nil ? "New combo":"Edit combo").font(.title2.bold());Spacer();Picker("Keys on",selection:$layer){ForEach(draft.document.layout.layers){Text($0.name).tag($0.position)}}.fixedSize()}
            EditableLabelField(title:"Combo name",text:$name)
            if complexOutput {Text("Choose a new output before saving. This replaces the imported multi-action or macro output with one key or shortcut.").font(.caption).foregroundStyle(.secondary)}
            Text("Select 2–8 keys · \(keys.count) selected").font(.callout).foregroundStyle(.secondary)
            KeyboardCanvas(state:draft.keyboard,layer:layer,highlightedKeys:keys,scrollFocusKeys:keys,selection:Binding(get:{nil},set:{if let i=$0 {if keys.contains(i){keys.remove(i)}else if keys.count<8{keys.insert(i)}}})).padding(.vertical,12)
            HStack {
                Text("Together they send").font(.callout.weight(.medium))
                Button {choosing=true} label:{if code.isEmpty {Label("Choose output…",systemImage:"plus.circle")}else{ActionLegend(action:KeyAction(code:code,layer:nil,description:nil),fallback:KeyAction(code:code,layer:nil,description:nil).label)}}.buttonStyle(.bordered)
            }
            Text("Enabled on layers").font(.callout.weight(.medium))
            Text("On other layers, the trigger keys must send the same actions.").font(.caption).foregroundStyle(.secondary)
            ScrollView(.horizontal,showsIndicators:true) {HStack(spacing:8){ForEach(draft.document.layout.layers){l in Toggle(l.name,isOn:Binding(get:{allowed.contains(l.position)},set:{if $0{allowed.insert(l.position)}else{allowed.remove(l.position)}})).toggleStyle(.button)}}}.frame(height:36)
            if let error {Text(error).foregroundStyle(.red).font(.callout)}
                }
            }
            Divider()
            HStack{Button("Cancel"){dismiss()}.keyboardShortcut(.cancelAction);Spacer();Button("Save Combo"){commit()}.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).keyboardShortcut(.defaultAction).disabled(keys.count<2 || code.isEmpty || allowed.isEmpty)}
        }.padding(24).frame(width:780,height:660).disabled(saving)
            .sheet(isPresented:$choosing){ActionPicker(catalog:draft.catalog ?? [],layers:[],initialCode:code,actionTitle:"Combo output",macroStep:true,restrictedActionReason:"Combo outputs currently support individual keys and modifier shortcuts."){code=$0;choosing=false}.frame(width:640,height:520)}
            .onAppear {
                let value=initial?.object ?? [:]
                name=value["name"]?.string ?? "";layer=value["layerIdx"]?.int ?? 0
                keys=Set((value["keyIndices"]?.array ?? []).compactMap(\.int))
                allowed=Set((value["allowedLayerIndices"]?.array ?? [.number(Double(layer))]).compactMap(\.int))
                code=complexOutput ? "":initialCode
            }
    }
    private func commit() {
        var value=initial?.object.mapValues(\.value) ?? [:]
        value["name"]=name;value["layerIdx"]=layer;value["keyIndices"]=keys.sorted();value["allowedLayerIndices"]=allowed.sorted();value["trigger"]=["tap":["code":code]]
        saving=true;Task{error=await save(value);saving=false;if error==nil{dismiss()}}
    }
}
