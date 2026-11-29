import Foundation

struct Keyboard: Decodable, Identifiable {
    let id: Int
    let name: String
    let model: String
    let pid: Int
    let serial: String
    let connected: Bool
    var transport:String? = nil
    var bluetoothID:String? = nil
    var presence:String? = nil
    enum CodingKeys:String,CodingKey {case id,name,model,pid,serial,connected,transport,presence;case bluetoothID="bluetooth_id"}
    var connectionName:String {transport=="bluetooth" ? "Bluetooth":"USB"}
}

struct ServiceConfig: Codable {
    var apiEnabled = false
    var autoConnect = false
    var bluetoothEnabled = false
    var heatmapEnabled = false
    var smartLayersEnabled = false
    var smartLayers: [SmartRule] = []
    enum CodingKeys: String, CodingKey {
        case apiEnabled = "api_enabled", autoConnect = "auto_connect"
        case bluetoothEnabled = "bluetooth_enabled"
        case heatmapEnabled = "heatmap_enabled", smartLayersEnabled = "smart_layers_enabled"
        case smartLayers = "smart_layers"
    }
    init() {}
    init(from decoder:Decoder)throws {
        let c=try decoder.container(keyedBy:CodingKeys.self)
        apiEnabled=try c.decodeIfPresent(Bool.self,forKey:.apiEnabled) ?? false
        autoConnect=try c.decodeIfPresent(Bool.self,forKey:.autoConnect) ?? false
        bluetoothEnabled=try c.decodeIfPresent(Bool.self,forKey:.bluetoothEnabled) ?? false
        heatmapEnabled=try c.decodeIfPresent(Bool.self,forKey:.heatmapEnabled) ?? false
        smartLayersEnabled=try c.decodeIfPresent(Bool.self,forKey:.smartLayersEnabled) ?? false
        smartLayers=try c.decodeIfPresent([SmartRule].self,forKey:.smartLayers) ?? []
    }
}

struct SmartRule: Codable, Identifiable {
    var bundleID: String
    var layout: String
    var layer: Int
    var id: String { "\(bundleID)/\(layout)" }
    enum CodingKeys: String, CodingKey { case bundleID = "bundle_id", layout, layer }
}

struct KeyPosition: Decodable {
    let x: Double, y: Double, row: Int, col: Int
    let w: Double, h: Double, r: Double
    let rx: Double?, ry: Double?
    var identity: String { "\(row):\(col)" }
}

struct KeyAction: Decodable {
    let code: String?
    let layer: Int?
    let description: String?
    let modifiers: [String:Bool]?
    let macro:JSONValue?
    var targetLayer:Int? {
        if let layer {return layer}
        let value=code ?? ""
        guard ["MO(","TG(","TO(","DF(","OSL(","TT(","LT(","LM("].contains(where:value.hasPrefix),let open=value.firstIndex(of:"(") else{return nil}
        return Int(value[value.index(after:open)...].split(whereSeparator:{$0=="," || $0==")"}).first ?? "")
    }
    var accessibleLabel:String {
        let base=KeyModifier(chord.1)?.name ?? (modifierChord.0.isEmpty ? label:KeyAction(code:chord.1,layer:layer,description:description).label)
        return (modifierGlyphs.map(\.name)+[base]).joined(separator:" + ")
    }
    var chord:([String],String) {
        (modifierChord.0.map(\.symbol),modifierChord.1)
    }
    var modifierChord:([KeyModifier],String) {
        var value=code ?? "",modifiers:[KeyModifier]=[]
        while let open=value.firstIndex(of:"("),value.last==")",let modifier=KeyModifier(String(value[..<open])) {if !modifiers.contains(modifier){modifiers.append(modifier)};value=String(value[value.index(after:open)..<value.index(before:value.endIndex)])}
        return (modifiers,value)
    }
    var modifierGlyphs:[KeyModifier] {
        var result=modifierChord.0
        for key in ["leftCtrl","rightCtrl","leftAlt","rightAlt","leftShift","rightShift","leftGui","rightGui"] where modifiers?[key]==true {
            let code=key.replacingOccurrences(of:"left",with:"L").replacingOccurrences(of:"right",with:"R").uppercased()
            if let modifier=KeyModifier(code),!result.contains(modifier){result.append(modifier)}
        }
        return result
    }
    init(code:String?,layer:Int?,description:String?,modifiers:[String:Bool]? = nil,macro:JSONValue? = nil) {self.code=code;self.layer=layer;self.description=description;self.modifiers=modifiers;self.macro=macro}
    var symbol: String? {
        if macro != nil && macro != .null {return "list.number"}
        guard code != nil else {return nil}
        let code=chord.1
        if code.hasPrefix("KG_SEQUENCE") {return "list.number"}
        let names:[String:String] = ["KC_BSPACE":"delete.left","KC_BSPC":"delete.left","KC_BACKSPACE":"delete.left","KC_DELETE":"delete.right","KC_DEL":"delete.right","KC_ENTER":"return","KC_ENT":"return","KC_TAB":"arrow.right.to.line","KC_SPACE":"space","KC_SPC":"space","KC_ESCAPE":"escape","KC_ESC":"escape","KC_LEFT":"arrow.left","KC_RGHT":"arrow.right","KC_RIGHT":"arrow.right","KC_UP":"arrow.up","KC_DOWN":"arrow.down","KC_HOME":"arrow.up.to.line","KC_END":"arrow.down.to.line","KC_PAGE_UP":"arrow.up.doc","KC_PGUP":"arrow.up.doc","KC_PAGE_DOWN":"arrow.down.doc","KC_PGDN":"arrow.down.doc","KC_TRANSPARENT":"arrow.down.forward","KC_TRNS":"arrow.down.forward","KC_AUDIO_MUTE":"speaker.slash","KC_MUTE":"speaker.slash","KC_AUDIO_VOL_UP":"speaker.wave.3","KC_VOLU":"speaker.wave.3","KC_AUDIO_VOL_DOWN":"speaker.wave.1","KC_VOLD":"speaker.wave.1","KC_MEDIA_PLAY_PAUSE":"playpause","KC_MPLY":"playpause","KC_MEDIA_NEXT_TRACK":"forward.end","KC_MNXT":"forward.end","KC_MEDIA_PREV_TRACK":"backward.end","KC_MPRV":"backward.end","KC_CAPS_LOCK":"capslock","KC_CAPS":"capslock","KC_MS_BTN1":"computermouse","KC_MS_BTN2":"computermouse","KC_MS_DBL_CLICK":"computermouse.fill"]
        if let value=names[code] {return value}
        if ["KC_LGUI","KC_RGUI","KC_LEFT_GUI","KC_RIGHT_GUI"].contains(code) {return "command"}
        if ["KC_LSHIFT","KC_RSHIFT","KC_LSFT","KC_RSFT","KC_LEFT_SHIFT","KC_RIGHT_SHIFT"].contains(code) {return "shift"}
        if ["KC_LCTRL","KC_RCTRL","KC_LCTL","KC_RCTL","KC_LEFT_CTRL","KC_RIGHT_CTRL"].contains(code) {return "control"}
        if ["KC_LALT","KC_RALT","KC_LEFT_ALT","KC_RIGHT_ALT"].contains(code) {return "option"}
        if targetLayer != nil {return "square.3.layers.3d"}
        if code.hasPrefix("OSM(") {return "hand.raised"}
        if code.hasPrefix("QK_MOUSE_") || code.hasPrefix("KC_KB_VOLUME") || code.hasPrefix("NAVIGATOR_") {return code.contains("VOLUME") ? "speaker.wave.2":"computermouse"}
        if code.hasPrefix("KG_RGB_") || code=="RGB" {return "lightbulb"}
        if ["BLE_MENU","BT_MENU"].contains(code) {return "antenna.radiowaves.left.and.right"}
        if ["ZSA_SHIP_MODE","ZSA_SHP"].contains(code) {return "power"}
        return nil
    }
    var label: String {
        if macro != nil && macro != .null {return "Macro"}
        if code=="KG_SEQUENCE" {return description.flatMap{$0.isEmpty ? nil:$0} ?? "Macro"}
        guard let code else { return "" }
        if let layer { return "\(code) \(layer)" }
        let names = ["KC_TRANSPARENT":"Transparent", "KC_TRNS":"Transparent", "KC_NO":"", "KC_SPACE":"Space", "KC_BSPACE":"Backspace", "KC_BSPC":"Backspace", "KC_ENTER":"Return", "KC_ENT":"Return", "KC_ESCAPE":"Esc", "KC_ESC":"Esc", "KC_LSHIFT":"Shift", "KC_LSFT":"Shift", "KC_RSHIFT":"Shift", "KC_RSFT":"Shift", "KC_LCTRL":"Ctrl", "KC_LCTL":"Ctrl", "KC_RCTRL":"Ctrl", "KC_RCTL":"Ctrl", "KC_LALT":"Option", "KC_RALT":"Option", "KC_LGUI":"Command", "KC_RGUI":"Command", "KC_LEFT":"Left", "KC_RIGHT":"Right", "KC_UP":"Up", "KC_DOWN":"Down", "KC_SCOLON":";", "KC_SCLN":";", "KC_QUOTE":"'", "KC_QUOT":"'", "KC_COMMA":",", "KC_COMM":",", "KC_DOT":".", "KC_SLASH":"/", "KC_SLSH":"/", "KC_MINUS":"−", "KC_MINS":"−", "KC_EQUAL":"=", "KC_EQL":"=", "KC_LBRACKET":"[", "KC_LBRC":"[", "KC_RBRACKET":"]", "KC_RBRC":"]", "KC_BSLASH":"\\", "KC_BSLS":"\\", "KC_GRAVE":"`", "KC_GRV":"`", "KC_TAB":"Tab", "KC_DELETE":"Del"]
        let aliases = ["KC_LEFT_GUI":"Command", "KC_RIGHT_GUI":"Command", "KC_LEFT_CTRL":"Ctrl", "KC_RIGHT_CTRL":"Ctrl", "KC_LEFT_SHIFT":"Shift", "KC_RIGHT_SHIFT":"Shift", "KC_LEFT_ALT":"Option", "KC_RIGHT_ALT":"Option", "CW_TOGG":"Caps Word"]
        let wireless=["BLE_MENU":"Bluetooth","BT_MENU":"Bluetooth","ZSA_SHIP_MODE":"Power off","ZSA_SHP":"Power off"]
        return names[code] ?? aliases[code] ?? wireless[code] ?? code.replacingOccurrences(of: "KC_", with: "")
    }
}
struct KeyModifier:Hashable {
    let symbol:String,side:String
    var name:String {"\(side=="L" ? "Left":"Right") \(["command":"Command","control":"Control","option":"Option","shift":"Shift"][symbol] ?? symbol)"}
    init?(_ raw:String) {
        let code=raw.replacingOccurrences(of:"KC_",with:"").replacingOccurrences(of:"LEFT_",with:"L").replacingOccurrences(of:"RIGHT_",with:"R")
        let names=["GUI":"command","CTL":"control","CTRL":"control","SFT":"shift","SHIFT":"shift","ALT":"option"]
        let aliases=["G":"LGUI","C":"LCTL","S":"LSFT","A":"LALT"]
        let expanded=raw.hasPrefix("KC_") ? code:aliases[code] ?? code
        guard let side=expanded.first,["L","R"].contains(String(side)),let symbol=names[String(expanded.dropFirst())] else{return nil}
        self.symbol=symbol;self.side=String(side)
    }
}
struct KeySpec: Decodable {
    let tap: KeyAction?
    let hold: KeyAction?
    let doubleTap: KeyAction?
    let tapHold: KeyAction?
    let customLabel: String?
    let about: String?
    let keyguru: EditableBinding?
    let glowColor: String?
    let tappingTerm: Int?
    var actions:[(stage:ActionStage,action:KeyAction)] {
        if let keyguru {
            return ActionStage.allCases.compactMap {stage in
                let code=keyguru.macros[stage.rawValue] != nil ? "KG_SEQUENCE":keyguru[keyPath:stage.path]
                return code.isEmpty ? nil:(stage,KeyAction(code:code,layer:nil,description:keyguru.macroLabels[stage.rawValue]))
            }
        }
        return [(ActionStage.tap,tap),(.hold,hold),(.doubleTap,doubleTap),(.tapHold,tapHold)].compactMap {stage,action in action.map{(stage,$0)}}
    }
    var primaryAction:KeyAction? {actions.first?.action}
    var secondaryAction:KeyAction? {actions.dropFirst().first?.action}
    var actionCount:Int {actions.count}
    var actionSummary:String {actions.isEmpty ? "No action":actions.map{"\($0.stage.title): \($0.action.accessibleLabel)"}.joined(separator:"\n")}
    var transparent:Bool {
        if let keyguru {return ["KC_TRANSPARENT","KC_TRNS"].contains(keyguru.tap) && keyguru.stages.dropFirst().allSatisfy(\.isEmpty) && keyguru.macros.isEmpty}
        return hold==nil && doubleTap==nil && tapHold==nil && (tap==nil || ["KC_TRANSPARENT","KC_TRNS"].contains(tap?.code ?? ""))
    }
    var label: String { customLabel.flatMap { $0.isEmpty ? nil : $0 } ?? primaryAction?.label ?? "" }
}
struct KeyboardLayer: Decodable, Identifiable {
    let title: String?
    let position: Int
    let keys: [KeySpec]
    let color:String?
    let automouse:Bool?
    var id: Int { position }
    var name: String { title.flatMap { $0.isEmpty ? nil : $0 } ?? "Layer \(position)" }
}
struct KeyboardLayout: Decodable {
    let title: String, identity: String
    let layers: [KeyboardLayer]
    let config:[String:JSONValue]?
    let navigators:[String:JSONValue]?
    let combos:[JSONValue]?
    func displayKey(layer:Int,index:Int)->(key:KeySpec?,inherited:Bool) {
        guard let key=layers.first(where:{$0.position==layer})?.keys[safe:index] else{return(nil,false)}
        // shortcut: only the highest active layer is reported; resolve intermediate fallthrough when the protocol supplies the full stack.
        if layer>0 && key.transparent,let base=layers.first(where:{$0.position==0})?.keys[safe:index],!base.transparent {return(base,true)}
        return(key,false)
    }
}

struct KeyboardState: Decodable {
    let devices: [Keyboard]
    let connected: Keyboard?
    let firmware: String
    let `protocol`: Int?
    let paired: Bool
    let pairing: [Int]
    let layer: Int
    let layerKnown: Bool
    let pressed: [String]
    let heatmap: [String: UInt64]
    let config: ServiceConfig
    let layout: KeyboardLayout?
    let geometry: [KeyPosition]
    let error: String?
    let foregroundApp: String?
    var navigator:NavigatorState? = nil
    var connecting:Bool? = nil
    var bluetoothError:String? = nil
    var batteries:KeyboardBatteries? = nil
    var model:String? = nil
    var keyboardModel:String? {connected?.model ?? model}
    enum CodingKeys: String, CodingKey {
        case devices, connected, firmware, `protocol`, paired, pairing, layer, pressed, heatmap, config, layout, geometry, error,navigator,connecting,batteries,model
        case bluetoothError="bluetooth_error"
        case foregroundApp = "foreground_app", layerKnown = "layer_known"
    }
    var layoutID: String? {
        let parts = firmware.split(separator: "/")
        return parts.count == 2 ? String(parts[0]) : nil
    }
}
struct KeyboardBattery:Decodable {let level:Int?,charging:Bool?,usb:Bool?}
struct KeyboardBatteries:Decodable {let left:KeyboardBattery,right:KeyboardBattery}
struct NavigatorState:Decodable {
    let tracking:Bool,interfaces:Int,x:Int64,y:Int64,scrollX:Int64,scrollY:Int64,contacts:Int,buttons:[Int],reports:UInt64,trail:[[Double]],error:String?
    enum CodingKeys:String,CodingKey{case tracking,interfaces,x,y,contacts,buttons,reports,trail,error,scrollX="scroll_x",scrollY="scroll_y"}
}
struct APIState: Decodable { let running: Bool; let socket: String; let error: String? }
struct ServiceReply: Decodable {
    let ok: Bool
    let state: KeyboardState?
    let api: APIState?
    let error: String?
    let version: String?
    let workbench: WorkbenchState?
    let draft: EditorDocument?
}

struct EditableBinding: Codable,Equatable {
    var tap = "", hold = "", doubleTap = "", tapHold = ""
    var tripleTap = "", tripleHold = "", behavior = "auto"
    var tappingTerm:Int?
    var macros:[String:[MacroStep]] = [:]
    var macroLabels:[String:String] = [:]
    var stages:[String] {[tap,hold,doubleTap,tapHold,tripleTap,tripleHold]}
    enum CodingKeys: String, CodingKey {case tap,hold,doubleTap = "double_tap",tapHold = "tap_hold",tripleTap = "triple_tap",tripleHold = "triple_hold",tappingTerm = "tapping_term",behavior,macros,macroLabels = "macro_labels"}
    init() {}
    init(from decoder:Decoder) throws {
        let c=try decoder.container(keyedBy:CodingKeys.self)
        tap=try c.decodeIfPresent(String.self,forKey:.tap) ?? "";hold=try c.decodeIfPresent(String.self,forKey:.hold) ?? ""
        doubleTap=try c.decodeIfPresent(String.self,forKey:.doubleTap) ?? "";tapHold=try c.decodeIfPresent(String.self,forKey:.tapHold) ?? ""
        tripleTap=try c.decodeIfPresent(String.self,forKey:.tripleTap) ?? "";tripleHold=try c.decodeIfPresent(String.self,forKey:.tripleHold) ?? ""
        tappingTerm=try c.decodeIfPresent(Int.self,forKey:.tappingTerm);behavior=try c.decodeIfPresent(String.self,forKey:.behavior) ?? "auto"
        if behavior.isEmpty {behavior="auto"}
        macros=try c.decodeIfPresent([String:[MacroStep]].self,forKey:.macros) ?? [:]
        macroLabels=try c.decodeIfPresent([String:String].self,forKey:.macroLabels) ?? [:]
    }
}
struct MacroStep:Codable,Hashable {var code:String;var delay:Int = 100}
enum ActionStage:String,CaseIterable,Identifiable {
    case tap,hold,doubleTap = "double_tap",tapHold = "tap_hold",tripleTap = "triple_tap",tripleHold = "triple_hold"
    var id:String {rawValue}
    var title:String {switch self {case .tap:"Tap";case .hold:"Hold";case .doubleTap:"Double tap";case .tapHold:"Tap, then hold";case .tripleTap:"Triple tap";case .tripleHold:"Double tap, then hold"}}
    var shortTitle:String {switch self {case .tap:"Tap";case .hold:"Hold";case .doubleTap:"Double tap";case .tapHold:"Tap + hold";case .tripleTap:"Triple tap";case .tripleHold:"Triple hold"}}
    var path:WritableKeyPath<EditableBinding,String> {switch self {case .tap:\.tap;case .hold:\.hold;case .doubleTap:\.doubleTap;case .tapHold:\.tapHold;case .tripleTap:\.tripleTap;case .tripleHold:\.tripleHold}}
}
struct KeyCatalogItem:Decodable,Identifiable {
    let code:String,label:String,category:String
    let aliases:[String]
    var basic:Bool? = nil
    var unavailableReason:String? = nil
    var header:String? = nil
    var displayName:String {code.hasPrefix("KC_KB_VOLUME") ? "Keyboard \(label)":code.hasPrefix("KC_KP_") ? "Keypad \(label)":code.hasPrefix("KC_NONUS_") ? "Non-US \(label)":label}
    var id:String{code}
    enum CodingKeys:String,CodingKey{case code,label,category,aliases,basic,header,unavailableReason="unavailable_reason"}
}
struct SettingEffect:Decodable,Identifiable {let id:String,title:String}
struct KeyboardSetting:Decodable,Identifiable {
    let key:String,title:String,group:String,unit:String,kind:String
    let `default`:JSONValue
    let min:Int,max:Int
    let description:String?
    let options:[SettingEffect]?
    var id:String{key}
    func matches(_ search:String)->Bool {search.isEmpty || [title,group,key,description ?? ""].contains{$0.localizedStandardContains(search)} || (options ?? []).contains{$0.title.localizedStandardContains(search)}}
}
struct BindingResult: Decodable {let binding: EditableBinding?;let error:String?}
struct DraftDocument: Decodable {let model:String,pid:Int,layout:KeyboardLayout}
struct EditorDocument: Decodable {
    let document:DraftDocument,geometry:[KeyPosition],bindings:[[BindingResult]]
    let buildIssue:String?
    let catalog:[KeyCatalogItem]?
    let settings:[KeyboardSetting]?
    var comboOutputs:[String]? = nil
    var canUndo:Bool? = nil
    var oryxIssue:String? = nil
    enum CodingKeys:String,CodingKey {case document,geometry,bindings,catalog,settings,buildIssue = "build_issue",canUndo = "can_undo",comboOutputs = "combo_outputs",oryxIssue = "oryx_issue"}
    var keyboard:KeyboardState {
        KeyboardState(devices:[],connected:nil,firmware:document.layout.identity,protocol:nil,paired:false,pairing:[],layer:0,layerKnown:true,pressed:[],heatmap:[:],config:ServiceConfig(),layout:document.layout,geometry:geometry,error:nil,foregroundApp:nil,model:document.model)
    }
}

enum JSONValue:Codable,Hashable {
    case string(String),number(Double),bool(Bool),object([String:JSONValue]),array([JSONValue]),null
    init(from decoder:Decoder)throws {let c=try decoder.singleValueContainer();if c.decodeNil(){self = .null}else if let v=try? c.decode(Bool.self){self = .bool(v)}else if let v=try? c.decode(Double.self){self = .number(v)}else if let v=try? c.decode(String.self){self = .string(v)}else if let v=try? c.decode([String:JSONValue].self){self = .object(v)}else{self = .array(try c.decode([JSONValue].self))}}
    func encode(to encoder:Encoder)throws {var c=encoder.singleValueContainer();switch self{case .string(let v):try c.encode(v);case .number(let v):try c.encode(v);case .bool(let v):try c.encode(v);case .object(let v):try c.encode(v);case .array(let v):try c.encode(v);case .null:try c.encodeNil()}}
    var string:String? {if case .string(let v)=self{return v};return nil}
    var bool:Bool {if case .bool(let v)=self{return v};return false}
    var number:Double {if case .number(let v)=self{return v};return 0}
    var int:Int? {if case .number(let v)=self{return Int(exactly:v)};return nil}
    var array:[JSONValue] {if case .array(let v)=self{return v};return []}
    var object:[String:JSONValue] {if case .object(let v)=self{return v};return [:]}
    var value:Any {switch self{case .string(let v):v;case .number(let v):v;case .bool(let v):v;case .object(let v):v.mapValues(\.value);case .array(let v):v.map(\.value);case .null:NSNull()}}
}
struct FirmwareJob: Decodable {
    let active:Bool,phase:String,message:String,progress:Double,artifact:String?,log:String
    var canCancel:Bool {active && !["erasing","writing","resetting"].contains(phase)}
}
struct WorkbenchState:Decodable {
    let localBuilds:Bool,hasDraft:Bool,job:FirmwareJob
    var flashing:Bool? = nil
    var oryxSync:Bool? = nil
    var wireless:Bool? = nil
    var preparedFirmware:PreparedFirmware? = nil
    enum CodingKeys:String,CodingKey {case job,localBuilds = "local_builds",hasDraft = "has_draft",flashing,oryxSync = "oryx_sync",wireless,preparedFirmware = "prepared_firmware"}
}
struct PreparedFirmware:Decodable {let path:String,revision:String,layoutID:String,model:String,pid:Int;enum CodingKeys:String,CodingKey {case path,revision,model,pid,layoutID = "layout_id"}}
