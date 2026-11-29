import SwiftUI

struct KeycapPreview:View {
    let code:String
    var size:CGFloat = 64
    var body:some View {
        let action=KeyAction(code:code,layer:nil,description:nil)
        Group {if action.symbol != nil || action.label.count<=4 {ActionLegend(action:action,fallback:action.label)}else{Image(systemName:"keyboard")}}
            .font(.system(size:size*0.36,weight:.medium,design:.rounded))
            .frame(width:size,height:size)
            .background {
                RoundedRectangle(cornerRadius:size*0.2).fill(Theme.keySide).offset(y:5)
                RoundedRectangle(cornerRadius:size*0.2).fill(LinearGradient(colors:[Theme.keyFace,Theme.keyShade],startPoint:.topLeading,endPoint:.bottomTrailing))
            }.shadow(color:.black.opacity(0.13),radius:3,y:6)
            .accessibilityHidden(true)
    }
}

struct ActionPicker:View {
    let catalog:[KeyCatalogItem]
    let layers:[KeyboardLayer]
    var initialCode=""
    var actionTitle="Choose an action"
    var macroStep=false
    var restrictedActionReason="Macros can send individual keys and modifier shortcuts; this action needs its own key."
    var showsTitle=true
    let choose:(String)->Void
    @Environment(\.dismiss) private var dismiss
    @State private var search=""
    @State private var category="All"
    @State private var selection:String?
    @State private var results:[KeyCatalogItem]=[]
    @State private var modifiers:Set<String>=[]
    @State private var side="L"
    @State private var advanced=false
    @State private var expression=""
    @FocusState private var focused:Bool
    private let categories=["All","Keys","Layers","Mouse & Navigator","Media","Lighting","System","International"]
    private var library:[KeyCatalogItem] {
        let layers=layers.flatMap {layer in [("MO","Hold"),("TG","Toggle"),("TO","Switch to"),("OSL","One-shot"),("DF","Default")].map {code,title in
            KeyCatalogItem(code:"\(code)(\(layer.position))",label:"\(title) \(layer.name)",category:"Layers",aliases:[layer.name])
        }}
        let oneShots=[("LCTL","Left Control"),("LSFT","Left Shift"),("LALT","Left Option"),("LGUI","Left Command"),("RCTL","Right Control"),("RSFT","Right Shift"),("RALT","Right Option"),("RGUI","Right Command"),("MEH","Meh"),("HYPR","Hyper")].map {code,title in KeyCatalogItem(code:"OSM(MOD_\(code))",label:"One-shot \(title)",category:"Modifiers",aliases:["sticky modifier",title])}
        return layers+oneShots+catalog
    }
    private var selected:KeyCatalogItem? {results.first{$0.code==selection} ?? library.first{$0.code==selection}}
    private func reason(_ item:KeyCatalogItem)->String? {item.unavailableReason ?? (macroStep && item.basic != true ? restrictedActionReason:nil)}
    private var selectedReason:String? {selected.flatMap(reason)}
    private var code:String {
        if advanced {return expression}
        return modifiers.sorted().reversed().reduce(selected?.code ?? "KC_NO"){"\($1)(\($0))"}
    }
    var body:some View {
        VStack(spacing:0) {
            if showsTitle {Text(actionTitle).font(.title3.weight(.semibold)).frame(maxWidth:.infinity,alignment:.leading).padding(.horizontal,24).padding(.top,24).padding(.bottom,16)}
            HStack(spacing:10) {
                Image(systemName:"magnifyingglass").foregroundStyle(.secondary)
                TextField("Find a key, shortcut, or action…",text:$search).textFieldStyle(.plain).focused($focused)
                    .onSubmit {complete()}.onKeyPress(.downArrow){move(1);return .handled}.onKeyPress(.upArrow){move(-1);return .handled}
            }.padding(12).background(Theme.plate,in:RoundedRectangle(cornerRadius:8)).padding(.horizontal,24).padding(.bottom,16).fixedSize(horizontal:false,vertical:true)
            HStack(spacing:0) {
                VStack(alignment:.leading,spacing:0) {
                    Picker("Show",selection:$category){ForEach(categories,id:\.self){Text($0).tag($0)}}.padding(.horizontal,12).padding(.bottom,8)
                    ScrollViewReader {proxy in
                        List(results.prefix(120),selection:$selection) {item in
                            HStack(spacing:10) {
                                Group {if let symbol=KeyAction(code:item.code,layer:nil,description:nil).symbol {Image(systemName:symbol)}else if item.label.count<=3 {Text(item.label)}else{Image(systemName:"keyboard")}}.frame(width:28).font(.system(size:15,weight:.medium)).foregroundStyle(reason(item)==nil ? Color.primary:Color.secondary)
                                VStack(alignment:.leading,spacing:3) {Text(item.displayName).lineLimit(1);if let reason=reason(item){Text(reason).font(.caption).foregroundStyle(.secondary).lineLimit(2)}}
                                Spacer(minLength:0)
                                if reason(item) != nil {Image(systemName:"lock").font(.caption).foregroundStyle(.secondary)}
                            }.padding(.vertical,6).contentShape(Rectangle()).tag(item.code).id(item.code)
                                .onTapGesture(count:2){selection=item.code;complete()}
                                .help(reason(item) ?? item.code)
                        }.listStyle(.sidebar).scrollContentBackground(.hidden)
                        .onChange(of:selection){_,value in if let value {proxy.scrollTo(value)}}
                    }.overlay {if results.isEmpty {ContentUnavailableView.search(text:search)}}
                }.frame(width:310)
                Divider()
                VStack(spacing:12) {
                    KeycapPreview(code:code,size:64).padding(.top,8).padding(.bottom,8)
                    VStack(spacing:5){Text(selected?.displayName ?? "Custom action").font(.system(size:18,weight:.semibold,design:.rounded)).multilineTextAlignment(.center);Text(code).font(.caption.monospaced()).foregroundStyle(.secondary).textSelection(.enabled).lineLimit(3)}
                    if let selectedReason {Label(selectedReason,systemImage:"lock").font(.callout).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)}
                    if (selected?.code.hasPrefix("KC_") == true || selected?.category=="Basic" || selected?.category=="Media") && !advanced {
                        Divider()
                        VStack(alignment:.leading,spacing:10) {
                            Text("Add modifiers").font(.callout.weight(.medium))
                            HStack(spacing:5) {modifier("CTL","control","Control");modifier("ALT","option","Option");modifier("SFT","shift","Shift");modifier("GUI","command","Command")}
                            Picker("Side",selection:$side){Text("Left").tag("L");Text("Right").tag("R")}.pickerStyle(.segmented).labelsHidden()
                        }
                    }
                    Spacer(minLength:0)
                    DisclosureGroup("Advanced keycode",isExpanded:$advanced) {
                        TextField("QMK keycode",text:$expression).font(.caption.monospaced()).textFieldStyle(.roundedBorder).onSubmit{complete()}.padding(.top,6)
                    }.font(.caption).onChange(of:advanced){_,value in if value {expression=modifiers.sorted().reversed().reduce(selected?.code ?? "KC_NO"){"\($1)(\($0))"}}}
                }.padding(16).frame(maxWidth:.infinity)
            }.padding(.horizontal,24).padding(.bottom,16).frame(maxHeight:.infinity)
            Divider()
            HStack(spacing:12) {
                Button("No Action"){choose("")}.buttonStyle(.borderless)
                Button("Transparent"){choose("KC_TRANSPARENT")}.buttonStyle(.borderless).disabled(macroStep).help(macroStep ? "Transparency belongs to a layer key, not a macro step":"Inherit the action from a lower layer")
                Spacer()
                Button("Cancel"){dismiss()}.keyboardShortcut(.cancelAction)
                Button("Use Action",action:complete).buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).keyboardShortcut(.defaultAction).disabled(selectedReason != nil || !advanced && selected==nil)
            }.padding(24).fixedSize(horizontal:false,vertical:true)
        }.frame(maxWidth:.infinity,maxHeight:.infinity).background(Theme.canvas).presentationBackground(Theme.canvas).tint(Theme.action)
        .onAppear {unpack();updateResults();focused=true}
        .onChange(of:search){_,_ in updateResults()}
        .onChange(of:category){_,_ in updateResults()}
    }
    private func modifier(_ name:String,_ symbol:String,_ title:String)->some View {
        Toggle(isOn:Binding(get:{modifiers.contains(side+name)},set:{if $0 {modifiers.insert(side+name)}else{modifiers.remove(side+name)}})){Image(systemName:symbol).frame(width:26,height:23)}.toggleStyle(.button).help(title).accessibilityLabel("\(side=="L" ? "Left":"Right") \(title)")
    }
    private func unpack(){
        var value=initialCode
        while let i=value.firstIndex(of:"("),value.last==")",["LCTL","LALT","LSFT","LGUI","RCTL","RALT","RSFT","RGUI"].contains(String(value[..<i])) {let name=String(value[..<i]);modifiers.insert(name);side=name.hasPrefix("R") ? "R":"L";value=String(value[value.index(after:i)..<value.index(before:value.endIndex)])}
        selection=value;expression=initialCode
    }
    private func group(_ item:KeyCatalogItem)->String {
        if item.category=="Layers" {return "Layers"}
        if item.code.hasPrefix("NAVIGATOR_") || item.code.hasPrefix("TRACKPAD_") || ["Mouse","Automouse","Doubleclick","Mouse Jiggler"].contains(item.category) || item.code.contains("SCROLL") {return "Mouse & Navigator"}
        if ["Basic","Modifiers","Internal"].contains(item.category){return "Keys"}
        if item.category=="Media" {return "Media"}
        if ["Rgb Matrix","Rgb","Led Matrix","Underglow","Backlight"].contains(item.category){return "Lighting"}
        if ["Quantum","Magic","System","Connection","defaults","User","Kb","Midi","Audio","Steno","Sequencer","Swap Hands","Macro","Joystick","Programmable Button"].contains(item.category){return "System"}
        return "International"
    }
    private func updateResults(){
        let term=search.trimmingCharacters(in:.whitespacesAndNewlines).lowercased()
        let initial=KeyAction(code:initialCode,layer:nil,description:nil).chord.1
        func rank(_ i:KeyCatalogItem)->Int {if term.isEmpty && i.code==initial {return -1};if !term.isEmpty && (i.code.lowercased()==term || i.label.lowercased()==term || i.aliases.contains{$0.lowercased()==term}) {return 0};if reason(i) != nil{return 10};if i.category=="Media"{return 1};if i.category=="Basic"{return 2};if i.category=="Layers"{return 3};if group(i)=="International"{return 5};return 4}
        let matches=library.filter {item in (category=="All" || group(item)==category) && (term.isEmpty || ([item.code,item.displayName,item.category]+item.aliases).contains{$0.lowercased().contains(term)})}
        let ranked:[(KeyCatalogItem,Int)]=matches.map{($0,rank($0))}
        results=ranked.sorted {a,b in a.1==b.1 ? a.0.label.localizedStandardCompare(b.0.label) == .orderedAscending:a.1<b.1}.map{$0.0}
        if !results.contains(where:{$0.code==selection}) {selection=results.first?.code}
    }
    private func move(_ delta:Int){guard !results.isEmpty else{return};let i=results.firstIndex{$0.code==selection} ?? 0;selection=results[min(results.count-1,max(0,i+delta))].code}
    private func complete(){if selectedReason==nil && (advanced || selected != nil) {choose(code)}}
}

struct ActionChoice:View {
    @Binding var code:String
    let catalog:[KeyCatalogItem]
    let layers:[KeyboardLayer]
    var title="Choose an action"
    @State private var picking=false
    var body:some View {
        Button {picking=true} label:{HStack(spacing:10) {if code.isEmpty {Image(systemName:"plus.circle");Text(title)}else if code=="KC_NO" {Label("Wait only",systemImage:"clock");Spacer()}else{ActionLegend(action:KeyAction(code:code,layer:nil,description:nil),fallback:KeyAction(code:code,layer:nil,description:nil).label);Spacer();Image(systemName:"chevron.up.chevron.down").font(.caption)}}.padding(10).frame(maxWidth:.infinity,alignment:.leading).background(Theme.plate,in:RoundedRectangle(cornerRadius:8))}
            .buttonStyle(.plain).sheet(isPresented:$picking){ActionPicker(catalog:catalog,layers:layers,initialCode:code,macroStep:true){code=$0.isEmpty ? "KC_NO":$0;picking=false}.frame(width:640,height:520)}
    }
}
