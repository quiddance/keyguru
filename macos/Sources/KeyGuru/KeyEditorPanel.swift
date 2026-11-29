import SwiftUI

struct KeyEditorPanel:View {
    let keyNumber:Int
    let initialBinding:EditableBinding
    let initialLabel:String
    let catalog:[KeyCatalogItem]
    let layers:[KeyboardLayer]
    var compact=false
    var inheritedKey:KeySpec? = nil
    let save:(EditableBinding,String) async -> String?
    var keyColor:String? = nil
    var saveAppearance:((String,String?) async -> String?)? = nil
    @State private var binding=EditableBinding()
    @State private var label=""
    @State private var editingAction:EditingAction?
    @State private var options=false
    @State private var optionBinding=EditableBinding()
    @State private var optionLabel=""
    @State private var undoBinding:EditableBinding?
    @State private var undoLabel=""
    @State private var saving=false
    @State private var appearance=false
    private var stages:[ActionStage] {ActionStage.allCases.filter{$0 == .tap || !binding[keyPath:$0.path].isEmpty || binding.macros[$0.rawValue] != nil}}
    var body:some View {
        VStack(alignment:.leading,spacing:18) {
            HStack(spacing:14) {
                KeycapPreview(code:inheritedKey?.primaryAction?.code ?? (binding.macros["tap"] != nil ? "KG_SEQUENCE":(binding.tap.isEmpty ? binding.hold:binding.tap)),size:44)
                VStack(alignment:.leading,spacing:3) {
                    Text(label.isEmpty ? (inheritedKey?.label ?? (binding.tap.isEmpty ? "Key \(keyNumber)":KeyAction(code:binding.tap,layer:nil,description:nil).label)):label).font(.system(size:18,weight:.semibold,design:.rounded))
                    Text(inheritedKey != nil ? "Transparent · base-layer preview":"Key \(keyNumber) · Choose an action to change it.").font(.caption).foregroundStyle(.secondary)
                }
                Spacer(minLength:8)
                HStack(spacing:4) {
                    if undoBinding != nil {
                        Button {undo()} label:{StudioToolIcon(symbol:"arrow.uturn.backward")}
                            .studioTooltip("Undo key edit","Restore this key’s previous actions.")
                    }
                    if let saveAppearance {
                        Button {appearance=true} label:{StudioToolIcon(symbol:"paintpalette",badge:keyColor.map(Theme.color) ?? Color.secondary.opacity(0.4))}
                            .studioTooltip("Key appearance","Edit the key’s label, emoji, and color.")
                            .sheet(isPresented:$appearance){KeyAppearanceEditor(label:initialLabel,color:keyColor,save:saveAppearance)}
                    }
                    Menu {ForEach(ActionStage.allCases){stage in Button("\(stage.title) Macro…"){editingAction=EditingAction(stage:stage,macro:true)}}} label:{StudioToolIcon(symbol:"list.number")}
                        .menuStyle(.borderlessButton).menuIndicator(.hidden).frame(width:32,height:32)
                        .background(Theme.plate.opacity(0.55),in:RoundedRectangle(cornerRadius:8))
                        .studioTooltip("Macros","Assign a sequence to a tap or hold action.")
                    Button {optionBinding=binding;optionLabel=label;options=true} label:{StudioToolIcon(symbol:"slider.horizontal.3")}
                        .studioTooltip("Key options","Adjust tap/hold timing and behavior.")
                }.buttonStyle(.plain)
            }
            let columns=min(compact ? 2:3,stages.count+1)
            VStack(spacing:10) {
                ForEach(0..<((stages.count+columns)/columns),id:\.self) {row in
                    HStack(spacing:10) {
                        ForEach(0..<columns,id:\.self) {column in
                            let index=row*columns+column
                            if index<stages.count {slot(stages[index]).frame(maxWidth:.infinity)}
                            else if index==stages.count {addAction.frame(maxWidth:.infinity,minHeight:58)}
                            else {Color.clear.frame(maxWidth:.infinity,minHeight:58)}
                        }
                    }
                }
            }
        }.disabled(saving)
        .onAppear{binding=initialBinding;label=initialLabel}
        .onChange(of:initialBinding){_,value in binding=value}
        .onChange(of:initialLabel){_,value in label=value}
        .sheet(item:$editingAction){request in
            let stage=request.stage
            ActionComposer(title:stage.title,code:binding[keyPath:stage.path],steps:binding.macros[stage.rawValue],macroLabel:binding.macroLabels[stage.rawValue] ?? "",catalog:catalog,layers:layers,startWithMacro:request.macro){code,steps,macroLabel in
                var next=binding;next[keyPath:stage.path]=code
                if let steps{next.macros[stage.rawValue]=steps;next.macroLabels[stage.rawValue]=macroLabel}else{next.macros.removeValue(forKey:stage.rawValue);next.macroLabels.removeValue(forKey:stage.rawValue)}
                let error=await persist(next,label:label);if error==nil{editingAction=nil};return error
            }.id(request.id)
        }
        .popover(isPresented:$options,arrowEdge:.bottom){
            VStack(alignment:.leading,spacing:16) {
                Text("Key options").font(.headline)
                HStack{Text("Tap / hold threshold");Spacer();TextField("Default",value:$optionBinding.tappingTerm,format:.number).textFieldStyle(.roundedBorder).frame(width:70);Text("ms")}
                Picker("Behavior",selection:$optionBinding.behavior){Text("Automatic").tag("auto");Text("Tap dance").tag("tap_dance")}
                Text("Automatic uses native dual-function keys for modifier and layer holds. Multiple tap stages use tap dance.").font(.caption).foregroundStyle(.secondary)
                HStack{Button("Cancel"){options=false};Spacer();Button("Save"){options=false;commit(optionBinding,label:optionLabel)}.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white)}
            }.padding(20).frame(width:340)
        }
    }
    private var addAction:some View {
        Menu {
            ForEach(ActionStage.allCases.filter{!stages.contains($0)}) {stage in Button(stage.title){editingAction=EditingAction(stage:stage,macro:false)}}
            Section("Macros") {ForEach(ActionStage.allCases){stage in Button("\(stage.title) Macro…"){editingAction=EditingAction(stage:stage,macro:true)}}}
        } label:{Label("Add action",systemImage:"plus").foregroundStyle(Theme.action)}.menuStyle(.borderlessButton)
    }
    private func slot(_ stage:ActionStage)->some View {
        let code=binding[keyPath:stage.path]
        let macro=binding.macros[stage.rawValue]
        return Button {editingAction=EditingAction(stage:stage,macro:macro != nil)} label:{
            HStack(spacing:12) {
                VStack(alignment:.leading,spacing:6) {
                    Text(stage.title).font(.caption.weight(.medium)).foregroundStyle(.secondary)
                    if let macro {Label(binding.macroLabels[stage.rawValue].flatMap{$0.isEmpty ? nil:$0} ?? "Macro · \(macro.count) steps",systemImage:"list.number").font(.body.weight(.medium))}
                    else if ["KC_TRANSPARENT","KC_TRNS"].contains(code) {Label("Transparent",systemImage:"arrow.down.right").font(.body.weight(.medium))}
                    else if code.isEmpty {Text("No action").foregroundStyle(.secondary)}
                    else {ActionLegend(action:KeyAction(code:code,layer:nil,description:nil),fallback:KeyAction(code:code,layer:nil,description:nil).label).font(.system(size:17,weight:.medium)).lineLimit(1)}
                }
                Spacer(minLength:0)
                Image(systemName:"chevron.up.chevron.down").font(.caption2).foregroundStyle(.secondary)
            }.padding(12).frame(maxWidth:.infinity,minHeight:54,alignment:.leading).background(Theme.plate,in:RoundedRectangle(cornerRadius:10))
        }.buttonStyle(.plain).help("Change \(stage.title.lowercased())").contextMenu {
            Button("Choose a Key…"){editingAction=EditingAction(stage:stage,macro:false)}
            Button("Edit Macro…"){editingAction=EditingAction(stage:stage,macro:true)}
            Divider()
            Button("Clear Action",role:.destructive){var next=binding;next[keyPath:stage.path]="";next.macros.removeValue(forKey:stage.rawValue);next.macroLabels.removeValue(forKey:stage.rawValue);commit(next,label:label)}
        }
    }
    private func commit(_ next:EditableBinding,label nextLabel:String){Task{_ = await persist(next,label:nextLabel)}}
    private func persist(_ next:EditableBinding,label nextLabel:String) async -> String? {
        let previous=binding,previousLabel=label
        saving=true;defer{saving=false}
        let error=await save(next,nextLabel)
        if error==nil {binding=next;label=nextLabel;undoBinding=previous;undoLabel=previousLabel}
        return error
    }
    private func undo(){guard let previous=undoBinding else{return};saving=true;Task {if await save(previous,undoLabel)==nil {binding=previous;label=undoLabel;undoBinding=nil};saving=false}}

}
private struct EditingAction:Identifiable {let stage:ActionStage,macro:Bool;var id:String{"\(stage.rawValue)-\(macro)"}}

struct SequenceEditor:View {
    @Binding var steps:[MacroStep]
    @Binding var name:String
    let catalog:[KeyCatalogItem]
    let layers:[KeyboardLayer]
    let save:([MacroStep]) async -> String?
    @State private var saving=false
    @State private var error:String?
    @Environment(\.dismiss) private var dismiss
    var body:some View {
        VStack(alignment:.leading,spacing:18) {
            Text("Keys play in order, with a pause after each step.").foregroundStyle(.secondary)
            EditableLabelField(title:"Macro label",text:$name)
            ScrollView {
                VStack(spacing:10){ForEach(steps.indices,id:\.self){i in
                    HStack(spacing:12) {
                        Text("\(i+1)").font(.caption.monospacedDigit()).foregroundStyle(.secondary).frame(width:20)
                        ActionChoice(code:Binding(get:{steps[i].code},set:{steps[i].code=$0}),catalog:catalog,layers:[])
                        TextField("Wait",value:$steps[i].delay,format:.number).textFieldStyle(.roundedBorder).frame(width:65);Text("ms").foregroundStyle(.secondary)
                        Menu {
                            Button("Move Earlier"){steps.swapAt(i,i-1)}.disabled(i==0)
                            Button("Move Later"){steps.swapAt(i,i+1)}.disabled(i==steps.count-1)
                            Divider();Button("Remove Step",role:.destructive){steps.remove(at:i)}
                        }label:{Image(systemName:"ellipsis.circle")}.menuStyle(.borderlessButton).fixedSize().accessibilityLabel("Step \(i+1) actions")
                    }
                }}
            }
            HStack {
                Button {steps.append(MacroStep(code:"KC_A"))} label:{Label("Add Key",systemImage:"plus")}
                Button {steps.append(MacroStep(code:"KC_NO",delay:100))} label:{Label("Add Pause",systemImage:"clock")}
            }.disabled(steps.count>=128)
            if let error {Label(error,systemImage:"exclamationmark.triangle").font(.callout).foregroundStyle(.red).textSelection(.enabled)}
            Divider()
            HStack(spacing:12) {Spacer();Button("Cancel"){dismiss()}.keyboardShortcut(.cancelAction);Button("Save Macro"){saving=true;Task{error=await save(steps);saving=false}}.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).keyboardShortcut(.defaultAction).disabled(steps.isEmpty || steps.contains{$0.code.isEmpty || !(0...5000).contains($0.delay)})}.fixedSize(horizontal:false,vertical:true)
        }.padding(.horizontal,24).padding(.bottom,24).frame(maxWidth:.infinity,maxHeight:.infinity).tint(Theme.action).disabled(saving)
    }
}
