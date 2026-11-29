import SwiftUI

struct DraftSettingsView:View {
    let draft:EditorDocument
    let send:([String:Any])->Void
    private let initialNavigatorSide:String
    @State private var search=""
    @State private var selection:String? = "Lighting"
    @State private var previewEffect="breathing"
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private let order=["Lighting","Tapping","Dual-function Keys","One-shot Keys","Holding","Auto Shift","Combos","Mouse Keys","Debounce","Hardware","Stenography","Navigator","International"]
    // Device selection below controls Navigator support; the legacy preference is not a second enable switch.
    private var settings:[KeyboardSetting] {(draft.settings ?? []).filter{$0.key != "enableNavigator" && $0.matches(search)}}
    private var groups:[String] {order.filter{group in settings.contains{$0.group==group} || group=="Navigator" && (search.isEmpty || group.localizedStandardContains(search)) || group=="International" && (search.isEmpty || languages.contains{$0.localizedStandardContains(search)} || group.localizedStandardContains(search))}}
    private var languages:[String] {Array(Set((draft.catalog ?? []).filter{$0.header != nil}.map(\.category))).sorted()}
    init(draft:EditorDocument,initialGroup:String = "Lighting",initialNavigatorSide:String = "right",send:@escaping ([String:Any])->Void) {
        self.draft=draft;self.send=send;self.initialNavigatorSide=initialNavigatorSide;self._selection=State(initialValue:initialGroup)
    }
    var body:some View {
        GeometryReader {proxy in
            HStack(spacing:0) {
                VStack(spacing:12) {
                    TextField("Find settings",text:$search).textFieldStyle(.roundedBorder).accessibilityLabel("Find keyboard settings").padding(.horizontal,12).padding(.top,16)
                    List(groups,id:\.self,selection:$selection) {group in
                        Label(group=="Lighting" ? "Lighting effects":group,systemImage:symbol(group)).padding(.vertical,5).tag(group)
                    }.listStyle(.sidebar).scrollContentBackground(.hidden).accessibilityLabel("Setting groups")
                }.frame(width:proxy.size.width<650 ? 164:198).background(Theme.sidebar.opacity(0.45))
                Divider()
                ScrollViewReader {scroll in ScrollView {
                    if let group=selection,groups.contains(group) {
                        VStack(alignment:.leading,spacing:20) {
                            VStack(alignment:.leading,spacing:6) {
                                Text(group=="Lighting" ? "Lighting effects":group).font(.system(.title2,design:.rounded,weight:.semibold))
                                Text(summary(group)).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                            }
                            if group=="Lighting",let setting=draft.settings?.first(where:{$0.kind=="effects"}),let options=setting.options,!options.isEmpty {
                                LightingEffectsPreview(keyboard:draft.keyboard,options:options,disabled:disabledEffects(setting),selection:Binding(get:{options.contains{$0.id==previewEffect} ? previewEffect:options[0].id},set:{previewEffect=$0}))
                                    .id("lighting-preview")
                                Divider()
                            }
                            ForEach(settings.filter{$0.group==group}) {setting in
                                if setting.kind=="effects" {effects(setting){id in
                                    previewEffect=id
                                    withAnimation(reduceMotion ? nil:.easeOut(duration:0.2)){scroll.scrollTo("lighting-preview",anchor:.top)}
                                }}
                                else {settingRow(setting)}
                                Divider()
                            }
                            if group=="Navigator" {NavigatorSettingsView(draft:draft,initialSide:initialNavigatorSide,send:send)}
                            if group=="International" {
                                Text("All available language keycodes can be found under International in the key picker. Match your computer’s input source to the keycodes you use.").font(.callout).foregroundStyle(.secondary)
                                ForEach(languages.filter{search.isEmpty || $0.localizedStandardContains(search) || group.localizedStandardContains(search)},id:\.self){Text($0).padding(.vertical,3)}
                            }
                            if let issue=draft.buildIssue {DisclosureGroup("Review before building"){Text(issue).font(.callout).textSelection(.enabled)}}
                        }.padding(proxy.size.width<650 ? 18:26).frame(maxWidth:760,alignment:.leading).frame(maxWidth:.infinity,alignment:.leading)
                    } else {ContentUnavailableView.search(text:search).frame(maxWidth:.infinity).padding(.top,40)}
                }.id(selection).accessibilityLabel("Keyboard settings details")}
            }
        }.onChange(of:search){_,_ in if !groups.contains(selection ?? "") {selection=groups.first}}
    }
    private func symbol(_ group:String)->String {switch group {case "Lighting":"lightbulb";case "Tapping":"hand.tap";case "Dual-function Keys":"rectangle.split.2x1";case "One-shot Keys":"1.circle";case "Holding":"hand.point.up.left";case "Auto Shift":"shift";case "Combos":"square.on.square";case "Mouse Keys":"cursorarrow.motionlines";case "Debounce":"waveform.path";case "Hardware":"keyboard";case "Stenography":"text.word.spacing";case "Navigator":"computermouse";default:"globe"}}
    private func summary(_ group:String)->String {switch group {case "Lighting":"Choose firmware lighting effects, brightness steps, and when the LEDs turn off.";case "Tapping":"Fine-tune tap timing and tap-dance behavior.";case "Dual-function Keys":"Choose how keys decide between their tap and hold actions.";case "One-shot Keys":"Control sticky modifiers, locking, and timeouts.";case "Holding":"Tune rolling keypresses and layer-switch behavior.";case "Auto Shift":"Hold ordinary keys to type their shifted characters.";case "Combos":"Adjust the timing and layer behavior of key combinations.";case "Mouse Keys":"Tune pointer and scrolling actions sent by keyboard keys.";case "Debounce":"Prevent a switch from registering unintended repeated presses.";case "Hardware":"Connection, compatibility, status lights, and optional firmware features.";case "Stenography":"Configure the serial protocol for your stenography software.";case "Navigator":"Set up your pointing device and its mouse layer.";default:"Language keycodes are available directly in the native key picker."}}
    private func settingRow(_ setting:KeyboardSetting)->some View {
        VStack(alignment:.leading,spacing:8) {
            HStack(alignment:.top,spacing:12) {
                VStack(alignment:.leading,spacing:5) {
                    Text(setting.title).font(.body.weight(.medium))
                    if let description=setting.description {Text(description).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)}
                }.frame(maxWidth:.infinity,alignment:.leading)
                if setting.kind != "number" {Toggle(setting.title,isOn:Binding(get:{value(setting).bool},set:{save(setting,.bool($0))})).labelsHidden().toggleStyle(.switch).controlSize(.small)}
                reset(setting)
            }
            if setting.kind=="number" {
                NumericSettingInput(title:setting.title,value:Int(value(setting).number),range:setting.min...setting.max,unit:setting.unit,defaultValue:Int(setting.default.number),usesSlider:setting.key != "oneShotTapToggle"){save(setting,.number(Double($0)))}
            }
        }.padding(.vertical,4)
    }
    private func effects(_ setting:KeyboardSetting,preview:@escaping (String)->Void)->some View {
        let options=setting.options ?? []
        let disabled=disabledEffects(setting)
        let matches=options.filter{search.isEmpty || $0.title.localizedStandardContains(search) || [setting.title,setting.group].contains{$0.localizedStandardContains(search)}}
        return VStack(alignment:.leading,spacing:16) {
            HStack {Text("Included effects").font(.headline);Spacer();reset(setting)}
            Text(setting.description ?? "").font(.callout).foregroundStyle(.secondary)
            HStack {Text("\(options.count-disabled.count) of \(options.count) included").font(.caption).foregroundStyle(.secondary);Spacer();Button("All"){save(setting,.array([]))};Button("None"){save(setting,.array(options.map{.string($0.id)}))}}.buttonStyle(.borderless).foregroundStyle(Theme.action)
            LazyVGrid(columns:[GridItem(.adaptive(minimum:190),alignment:.leading)],alignment:.leading,spacing:14) {
                ForEach(matches) {effect in
                    HStack(spacing:8) {
                        Toggle(isOn:Binding(get:{!disabled.contains(effect.id)},set:{enabled in var next=disabled;if enabled {next.remove(effect.id)}else{next.insert(effect.id)};save(setting,.array(next.sorted().map{.string($0)}))})){Text(effect.title).fixedSize(horizontal:false,vertical:true)}.toggleStyle(.checkbox).frame(maxWidth:.infinity,alignment:.leading)
                        Button{preview(effect.id)} label:{Image(systemName:previewEffect==effect.id ? "eye.fill":"eye")}
                            .buttonStyle(.borderless).foregroundStyle(previewEffect==effect.id ? Theme.action:Color.secondary)
                            .accessibilityLabel("Preview \(effect.title)").help("Preview \(effect.title) without changing the firmware")
                    }
                }
            }
        }
    }
    private func disabledEffects(_ setting:KeyboardSetting)->Set<String> {if case .array(let values)=value(setting){return Set(values.compactMap(\.string))};return []}
    private func reset(_ setting:KeyboardSetting)->some View {Button {send(["op":"set_setting","key":setting.key,"value":NSNull()])} label:{Image(systemName:"arrow.uturn.backward")}.buttonStyle(.borderless).help("Reset \(setting.title)").accessibilityLabel("Reset \(setting.title)").disabled(draft.document.layout.config?[setting.key]==nil)}
    private func value(_ setting:KeyboardSetting)->JSONValue {draft.document.layout.config?[setting.key] ?? setting.default}
    private func save(_ setting:KeyboardSetting,_ value:JSONValue){send(["op":"set_setting","key":setting.key,"value":value.value])}
}

struct NavigatorSettingsView:View {
    let draft:EditorDocument
    let send:([String:Any])->Void
    @State private var side="right"
    init(draft:EditorDocument,initialSide:String = "right",send:@escaping ([String:Any])->Void) {
        self.draft=draft;self.send=send;self._side=State(initialValue:initialSide=="left" ? "left":"right")
    }
    private var nav:[String:JSONValue] {draft.document.layout.navigators?[side]?.object ?? [:]}
    var body:some View {
        VStack(alignment:.leading,spacing:20) {
            Picker("Side",selection:$side){Text("Left").tag("left");Text("Right").tag("right")}.pickerStyle(.segmented).frame(maxWidth:260)
            Picker("Navigator",selection:Binding(get:{nav["kind"]?.string ?? "none"},set:{kind in if kind=="none"{send(["op":"set_navigator","side":side,"value":NSNull()])}else if LayoutNavigator.canAssign(kind,side:side,layout:draft.document.layout){var v=nav;v["kind"] = .string(kind);save(v)}})) {
                Text("None").tag("none")
                ForEach(["trackball","trackpad"],id:\.self){kind in
                    let available=LayoutNavigator.canAssign(kind,side:side,layout:draft.document.layout)
                    Text(available ? kind.capitalized:"\(kind.capitalized) (already on \(side=="left" ? "right":"left"))").tag(kind).disabled(!available)
                }
            }
            if nav["kind"]?.string != nil {
                if nav["kind"]?.string=="trackpad" {NavigatorCompanionLink();Divider()}
                VStack(alignment:.leading,spacing:16) {
                    number(nav["kind"]?.string=="trackball" ? "Sensitivity":"Mouse fallback sensitivity",key:"sensitivity",default:nav["kind"]?.string=="trackball" ? 40:30,range:1...125)
                    number("Rotation",key:"rotation",default:0,range: -180...180,unit:"°")
                    if nav["kind"]?.string=="trackball" {
                    number("Scroll divider",key:"scrollSensitivity",default:50,range:1...100)
                    toggle("Invert horizontal scrolling",key:"invertScrollX")
                    toggle("Invert vertical scrolling",key:"invertScrollY")
                    toggle("Scroll only",key:"scrollOnly")
                    number("Aim divider",key:"aimDivider",default:3,range:1...10)
                    number("Turbo multiplier",key:"turboMultiplier",default:3,range:1...10)
                    DisclosureGroup("Speed and scrolling by layer") {
                        layerSelection("Aim",key:"aimLayers")
                        layerSelection("Turbo",key:"turboLayers")
                        layerSelection("Drag scroll",key:"dragScrollLayers")
                    }
                    }
                }
                Divider()
                Text("Mouse layer").font(.headline)
                Picker("Activate on movement",selection:Binding(get:{draft.document.layout.layers.first{$0.automouse==true}?.position ?? -1},set:{layer in send(["op":"set_automouse_layer","layer":max(0,layer),"enabled":layer>=0])})) {Text("Disabled").tag(-1);ForEach(draft.document.layout.layers){Text($0.name).tag($0.position)}}
                number("Activation threshold",key:"automouseThreshold",default:10,range:0...100)
                number("Return after inactivity",key:"automouseTime",default:650,range:1...10000,unit:"ms")
                toggle("Press a key to exit the mouse layer",key:"oneShotAutoMouse")
                number("Press-to-exit idle timeout",key:"oneShotAutoMouseTimeout",default:0,range:0...60,unit:"seconds")
                if nav["kind"]?.string=="trackpad" {Text("These layout controls affect firmware and mouse fallback. Configure Mac gestures in ZSA Navigator.").font(.callout).foregroundStyle(.secondary)}
            }
        }
    }
    private func number(_ title:String,key:String,default defaultValue:Int,range:ClosedRange<Int>,unit:String="")->some View {
        let selectedSide=side,original=nav
        return VStack(alignment:.leading,spacing:8) {
            Text(title).font(.body.weight(.medium))
            NumericSettingInput(title:title,value:original[key]?.int ?? defaultValue,range:range,unit:unit,defaultValue:defaultValue){newValue in
                var next=original;next[key] = .number(Double(newValue))
                send(["op":"set_navigator","side":selectedSide,"value":next.mapValues(\.value)])
            }.id("\(selectedSide):\(key)")
        }
    }
    private func toggle(_ title:String,key:String)->some View {Toggle(title,isOn:Binding(get:{nav[key]?.bool ?? false},set:{var v=nav;v[key] = .bool($0);save(v)})).toggleStyle(.switch).controlSize(.small)}
    private func layerSelection(_ title:String,key:String)->some View {
        VStack(alignment:.leading,spacing:8) {
            Text(title).font(.callout.weight(.medium))
            ForEach(draft.document.layout.layers){layer in
                Toggle(layer.name,isOn:Binding(get:{if case .array(let values)=nav[key]{return values.contains(.number(Double(layer.position)))};return false},set:{enabled in
                    var values:[JSONValue]=[];if case .array(let current)=nav[key]{values=current};let value=JSONValue.number(Double(layer.position));values.removeAll{$0==value};if enabled{values.append(value)};var next=nav;next[key] = .array(values);save(next)
                })).toggleStyle(.checkbox)
            }
        }.padding(.vertical,8)
    }
    private func save(_ value:[String:JSONValue]){send(["op":"set_navigator","side":side,"value":value.mapValues(\.value)])}
}
