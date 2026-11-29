import AppKit
import SwiftUI
import ImageIO

@main
struct DesignPreview: App {
    @StateObject private var model=ServiceModel(client:ServiceClient(directory:Bundle.main.bundleURL.deletingLastPathComponent().appendingPathComponent("preview-data")))
    @State private var dark=false
    @State private var compact=false
    @State private var keyboard="voyager"
    init() {
        if let flag=CommandLine.arguments.firstIndex(of:"--export-blueprints") {
            do {
                guard CommandLine.arguments.indices.contains(flag+1) else {throw CocoaError(.fileWriteInvalidFileName)}
                try Self.exportBlueprints(to:URL(fileURLWithPath:CommandLine.arguments[flag+1]))
                exit(0)
            } catch {fputs("Blueprint export failed: \(error)\n",stderr);exit(1)}
        }
    }
    @MainActor private static func exportBlueprints(to directory:URL) throws {
        try FileManager.default.createDirectory(at:directory,withIntermediateDirectories:true)
        var manifest:[String:Any]=[:]
        let unit:CGFloat=162
        let blank=try JSONDecoder().decode(KeySpec.self,from:Data("{}".utf8))
        for (name,profile) in KeyboardBlueprint.all.sorted(by:{$0.key<$1.key}) {
            let layer=KeyboardLayer(title:nil,position:0,keys:Array(repeating:blank,count:profile.geometry.count),color:nil,automouse:nil)
            let layout=KeyboardLayout(title:name,identity:"verification",layers:[layer],config:nil,navigators:nil,combos:nil)
            let state=KeyboardState(devices:[],connected:nil,firmware:"",protocol:nil,paired:false,pairing:[],layer:0,layerKnown:true,pressed:[],heatmap:[:],config:ServiceConfig(),layout:layout,geometry:profile.geometry,error:nil,foregroundApp:nil,model:name)
            let bounds=KeyboardHousing.bounds(for:profile.geometry,model:name)
            let view=KeyboardView(state:state,layer:0,selection:.constant(nil))
                .frame(width:bounds.width*unit,height:bounds.height*unit).environment(\.colorScheme,.light)
            let renderer=ImageRenderer(content:view);renderer.scale=1
            guard let image=renderer.cgImage,let destination=CGImageDestinationCreateWithURL(directory.appendingPathComponent("\(name).png") as CFURL,"public.png" as CFString,1,nil) else {throw CocoaError(.fileWriteUnknown)}
            CGImageDestinationAddImage(destination,image,nil)
            guard CGImageDestinationFinalize(destination) else {throw CocoaError(.fileWriteUnknown)}
            manifest[name]=["image":"\(name).png","pixels_per_unit":unit,"bounds":[bounds.minX,bounds.minY,bounds.width,bounds.height]]
        }
        try JSONSerialization.data(withJSONObject:manifest,options:[.prettyPrinted,.sortedKeys]).write(to:directory.appendingPathComponent("manifest.json"))
    }
    var body:some Scene {
        WindowGroup("KeyGuru · Design Preview") {
            VStack(spacing:0) {
                if keyboard=="gallery" {
                    ScrollView {
                        VStack(alignment:.leading,spacing:28) {
                            ForEach(["voyager","wireless_voyager","moonlander","ergodox","planck"],id:\.self) {name in
                                let state=previewReply(name).state!
                                Text(name.capitalized).font(.title2.bold())
                                KeyboardView(state:state,layer:0,selection:.constant(nil))
                                Divider()
                            }
                        }.padding(32)
                    }
                } else {ContentView(model:model)}
                HStack {
                    Text("Synthetic data").font(.caption).foregroundStyle(.secondary)
                    Spacer()
                    Picker("Keyboard",selection:$keyboard){ForEach(["voyager","wireless_voyager","moonlander","ergodox","planck","actions","navigators","gallery"],id:\.self){Text($0.replacingOccurrences(of:"_",with:" ").capitalized).tag($0)}}.labelsHidden().frame(width:160)
                    Toggle("Compact",isOn:$compact).toggleStyle(.switch).controlSize(.small).accessibilityLabel("Compact window")
                    Toggle("Dark",isOn:$dark).toggleStyle(.switch).controlSize(.small).accessibilityLabel("Dark appearance")
                }.padding(.horizontal,18).padding(.vertical,8).background(Theme.canvas)
            }
            .frame(width:compact ? min(720,previewWidth):previewWidth,height:compact ? 500:720)
            .preferredColorScheme(dark ? .dark : .light)
            .onAppear{loadKeyboard()}.onChange(of:keyboard){_,_ in loadKeyboard()}
        }.defaultSize(width:previewWidth,height:720).defaultPosition(.center).windowResizability(.contentSize)
    }
    private var previewWidth:CGFloat {min(820,(NSScreen.main?.visibleFrame.width ?? 840)-20)}
    private func loadKeyboard() {
        guard keyboard != "gallery" else{return}
        model.reply=previewReply(keyboard)
        model.draft=model.reply?.draft;model.running=true
    }
    private func previewReply(_ keyboard:String)->ServiceReply {
        let complex=keyboard=="actions",dual=keyboard=="navigators",keyboard=["actions","navigators"].contains(keyboard) ? "voyager":keyboard
        let data=try! Data(contentsOf:Bundle.main.url(forResource:"voyager",withExtension:"json")!)
        var value=try! JSONSerialization.jsonObject(with:data) as! [String:Any]
        let geometries=try! JSONSerialization.jsonObject(with:Data(contentsOf:Bundle.main.url(forResource:"geometry",withExtension:"json")!)) as! [String:[[String:Any]]]
        let geometry=geometries[keyboard]!
        var calibratedState=value["state"] as! [String:Any],calibratedDraft=value["draft"] as! [String:Any]
        calibratedState["geometry"]=geometry;calibratedDraft["geometry"]=geometry
        value["state"]=calibratedState;value["draft"]=calibratedDraft
        if keyboard != "voyager" {
            let keys=geometry.indices.map{i -> [String:Any] in
                if i==1 {return ["tap":["code":"KC_A"],"hold":["code":"KC_RIGHT_CTRL"]]}
                if i==2 {return ["tap":["code":"RGUI(LSFT(KC_C))"]]}
                return ["tap":["code":"KC_\(String(UnicodeScalar(65+i%26)!))"]]
            }
            let layout:[String:Any]=["title":"\(keyboard.capitalized) · design preview","identity":"local/preview-\(keyboard)","layers":[["position":0,"title":"Main","keys":keys]]]
            var state=value["state"] as! [String:Any]
            state["layout"]=layout;state["geometry"]=geometry;state["pressed"]=[]
            var device=state["connected"] as! [String:Any];device["model"]=keyboard;device["name"]="\(keyboard.replacingOccurrences(of:"_",with:" ").capitalized) (preview)";state["connected"]=device
            if keyboard=="wireless_voyager" {device["pid"]=0x1978;device["transport"]="bluetooth";device["bluetooth_id"]="preview";state["connected"]=device;state["devices"]=[device];state["protocol"]=6;state["batteries"]=["left":["level":84,"charging":false,"usb":false],"right":["level":71,"charging":true,"usb":true]]}
            value["state"]=state
            var draft=value["draft"] as! [String:Any]
            draft["geometry"]=geometry;draft["document"]=["model":keyboard,"pid":keyboard=="wireless_voyager" ? 0x1978:keyboard=="moonlander" ? 0x1969:keyboard=="ergodox" ? 0x4974:0xc6ce,"layout":layout]
            draft["bindings"]=[geometry.indices.map{_ in ["binding":["tap":"KC_A"]]}]
            value["draft"]=draft
        }
        if complex {
            let binding:[String:Any]=["tap":"RGUI(LSFT(KC_A))","hold":"KC_RALT","double_tap":"KC_MEDIA_PLAY_PAUSE","tap_hold":"MO(2)","triple_tap":"LCTL(LALT(LSFT(LGUI(KC_Z))))","macros":["triple_hold":[["code":"KC_A","delay":100]]],"macro_labels":["triple_hold":"Launch"]]
            var state=value["state"] as! [String:Any],layout=state["layout"] as! [String:Any],layers=layout["layers"] as! [[String:Any]],keys=layers[0]["keys"] as! [[String:Any]]
            keys[0]=["keyguru":binding];layers[0]["keys"]=keys;layout["layers"]=layers;state["layout"]=layout;value["state"]=state
            var draft=value["draft"] as! [String:Any],document=draft["document"] as! [String:Any],bindings=draft["bindings"] as! [[[String:Any]]]
            document["layout"]=layout;draft["document"]=document;bindings[0][0]=["binding":binding];draft["bindings"]=bindings;value["draft"]=draft
        }
        if dual {
            let navigators:[String:Any]=["left":["kind":"trackpad","sensitivity":30],"right":["kind":"trackball","sensitivity":40]]
            var state=value["state"] as! [String:Any],layout=state["layout"] as! [String:Any]
            layout["navigators"]=navigators;state["layout"]=layout;value["state"]=state
            var draft=value["draft"] as! [String:Any],document=draft["document"] as! [String:Any]
            document["layout"]=layout;draft["document"]=document;value["draft"]=draft
        }
        return try! JSONDecoder().decode(ServiceReply.self,from:JSONSerialization.data(withJSONObject:value))
    }
}
