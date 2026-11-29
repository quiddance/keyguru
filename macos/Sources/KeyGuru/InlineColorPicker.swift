import AppKit
import SwiftUI

struct InlineColorPicker:View {
    let title:String
    @Binding var selection:Color
    @State private var value=PickerColor()
    @State private var hex=""
    @State private var invalidHex=false
    @FocusState private var hexFocused:Bool
    @FocusState private var padFocused:Bool
    @FocusState private var hueFocused:Bool
    @Environment(\.isEnabled) private var enabled
    private let swatches:[(String,String)]=[("Apricot","#FFAE64"),("Coral","#FF6257"),("Yellow","#F9CE52"),("Mint","#69D29C"),("Teal","#36B9B0"),("Blue","#58AAFF"),("Violet","#9473F5"),("White","#FFFFFF"),("Black","#000000")]
    init(_ title:String,selection:Binding<Color>) {
        self.title=title;self._selection=selection
        var initial=PickerColor();initial.synchronize(selection.wrappedValue)
        self._value=State(initialValue:initial);self._hex=State(initialValue:Theme.hex(selection.wrappedValue))
    }
    var body:some View {
        VStack(alignment:.leading,spacing:10) {
            HStack(spacing:10) {
                Text(title).font(.callout.weight(.medium))
                Spacer(minLength:8)
                RoundedRectangle(cornerRadius:5).fill(selection).frame(width:28,height:24)
                    .overlay(RoundedRectangle(cornerRadius:5).strokeBorder(.primary.opacity(0.15),lineWidth:0.5)).accessibilityHidden(true)
                TextField("#RRGGBB",text:$hex).font(.system(.callout,design:.monospaced)).textFieldStyle(.roundedBorder).labelsHidden().frame(width:88)
                    .focused($hexFocused).accessibilityLabel("\(title) hex value")
                    .onSubmit{commitHex()}
            }
            saturationBrightness
            hueStrip
            HStack(spacing:6) {
                ForEach(swatches,id:\.1) {name,hex in
                    let selected=Theme.hex(selection)==hex
                    Button {choose(Theme.color(hex))} label:{
                        RoundedRectangle(cornerRadius:5).fill(Theme.color(hex)).frame(width:24,height:24)
                            .overlay(RoundedRectangle(cornerRadius:5).strokeBorder(.primary.opacity(0.15),lineWidth:0.5))
                            .overlay {if selected {Image(systemName:"checkmark").font(.system(size:11,weight:.bold)).foregroundStyle(Theme.keyLighting(hex,inherited:false).ink)}}
                    }.buttonStyle(.plain).accessibilityLabel("\(title), \(name), \(hex)")
                        .accessibilityAddTraits(selected ? .isSelected:[]).help(name)
                }
            }
            if invalidHex {Text("Use 3 or 6 hex digits, such as #FA6 or #FFAE64.").font(.caption).foregroundStyle(.red).fixedSize(horizontal:false,vertical:true)}
        }.foregroundStyle(.primary).opacity(enabled ? 1:0.45)
        .onChange(of:selection){_,color in
            if Theme.hex(color) != Theme.hex(value.color) {value.synchronize(color)}
            if !hexFocused {hex=Theme.hex(color);invalidHex=false}
        }
        .onChange(of:hexFocused){_,focused in if !focused {commitHex(revertInvalid:true)}}
    }
    private var saturationBrightness:some View {
        GeometryReader {proxy in
            ZStack(alignment:.topLeading) {
                Color(hue:value.hue,saturation:1,brightness:1)
                LinearGradient(colors:[.white,.white.opacity(0)],startPoint:.leading,endPoint:.trailing)
                LinearGradient(colors:[.black.opacity(0),.black],startPoint:.top,endPoint:.bottom)
                Circle().stroke(.black.opacity(0.55),lineWidth:4).overlay(Circle().stroke(.white,lineWidth:2)).frame(width:13,height:13)
                    .position(x:min(proxy.size.width-8,max(8,value.saturation*proxy.size.width)),y:min(proxy.size.height-8,max(8,(1-value.brightness)*proxy.size.height)))
            }.clipShape(RoundedRectangle(cornerRadius:8)).contentShape(RoundedRectangle(cornerRadius:8))
                .overlay(RoundedRectangle(cornerRadius:8).strokeBorder(padFocused ? Theme.action:Color.primary.opacity(0.15),lineWidth:padFocused ? 2:0.5))
                .gesture(DragGesture(minimumDistance:0).onChanged{event in
                    guard enabled else{return};padFocused=true
                    value.set(position:event.location,size:proxy.size);publish()
                })
        }.frame(height:120).focusable(enabled).focused($padFocused)
            .onMoveCommand {direction in
                guard enabled else{return}
                switch direction {case .left:value.saturation=max(0,value.saturation-0.02);case .right:value.saturation=min(1,value.saturation+0.02);case .up:value.brightness=min(1,value.brightness+0.02);case .down:value.brightness=max(0,value.brightness-0.02);default:return};publish()
            }.help("Arrow keys adjust saturation and brightness")
            .accessibilityRepresentation {
                VStack {
                    Slider(value:component(\.saturation),in:0...1){Text("\(title) saturation")}.accessibilityValue("\(Int(value.saturation*100)) percent")
                    Slider(value:component(\.brightness),in:0...1){Text("\(title) brightness")}.accessibilityValue("\(Int(value.brightness*100)) percent")
                }
            }
    }
    private var hueStrip:some View {
        GeometryReader {proxy in
            ZStack(alignment:.leading) {
                LinearGradient(colors:(0...6).map{Color(hue:Double($0)/6,saturation:1,brightness:1)},startPoint:.leading,endPoint:.trailing)
                    .frame(height:12).clipShape(Capsule())
                Circle().fill(Color(hue:value.hue,saturation:1,brightness:1)).frame(width:16,height:16)
                    .overlay(Circle().stroke(.black.opacity(0.5),lineWidth:4)).overlay(Circle().stroke(.white,lineWidth:2))
                    .position(x:min(proxy.size.width-8,max(8,value.hue*proxy.size.width)),y:11)
            }.frame(height:22).contentShape(Rectangle())
                .gesture(DragGesture(minimumDistance:0).onChanged{event in
                    guard enabled else{return};hueFocused=true
                    value.hue=min(1,max(0,event.location.x/max(proxy.size.width,1)));publish()
                })
        }.frame(height:22).focusable(enabled).focused($hueFocused)
            .overlay(RoundedRectangle(cornerRadius:6).strokeBorder(hueFocused ? Theme.action:.clear,lineWidth:2))
            .onMoveCommand {direction in
                guard enabled else{return}
                let delta:Double=direction == .left || direction == .down ? -0.01:0.01
                value.hue=min(1,max(0,value.hue+delta));publish()
            }.accessibilityRepresentation {
                Slider(value:component(\.hue),in:0...1){Text("\(title) hue")}.accessibilityValue("\(Int(value.hue*360)) degrees")
            }
    }
    private func component(_ path:WritableKeyPath<PickerColor,Double>)->Binding<Double> {
        Binding(get:{value[keyPath:path]},set:{newValue in guard enabled else{return};value[keyPath:path]=min(1,max(0,newValue));publish()})
    }
    private func publish() {guard enabled else{return};selection=value.color;hex=Theme.hex(value.color);invalidHex=false}
    private func choose(_ color:Color) {guard enabled else{return};value.synchronize(color);selection=color;hex=Theme.hex(color);invalidHex=false}
    private func commitHex(revertInvalid:Bool=false) {
        guard enabled else{return}
        guard let color=PickerColor.parse(hex) else {invalidHex=true;if revertInvalid {hex=Theme.hex(selection)};return}
        choose(color)
    }
}

struct PickerColor {
    var hue=0.0,saturation=1.0,brightness=1.0
    var color:Color {Color(hue:hue,saturation:saturation,brightness:brightness)}
    mutating func synchronize(_ color:Color) {
        guard let rgb=NSColor(color).usingColorSpace(.sRGB) else{return}
        if rgb.brightnessComponent>0 {
            saturation=Double(rgb.saturationComponent)
            if saturation>0 {hue=Double(rgb.hueComponent)}
        }
        brightness=Double(rgb.brightnessComponent)
    }
    mutating func set(position:CGPoint,size:CGSize) {
        saturation=min(1,max(0,position.x/max(size.width,1)))
        brightness=min(1,max(0,1-position.y/max(size.height,1)))
    }
    static func parse(_ text:String)->Color? {
        var hex=text.trimmingCharacters(in:.whitespacesAndNewlines)
        if hex.hasPrefix("#"){hex.removeFirst()}
        guard [3,6].contains(hex.count),hex.unicodeScalars.allSatisfy({CharacterSet(charactersIn:"0123456789abcdefABCDEF").contains($0)}) else{return nil}
        if hex.count==3 {hex=hex.map{String(repeating:String($0),count:2)}.joined()}
        return Theme.color(hex)
    }
}
