import SwiftUI

struct KeyboardView: View {
    let state: KeyboardState
    let layer: Int
    var heatmap = false
    var showLighting = false
    var highlightedKeys:Set<Int> = []
    var keyIDs:[Int:Int] = [:]
    var openNavigator:((String)->Void)? = nil
    var navigatorModel:ServiceModel? = nil
    @Binding var selection: Int?

    static func center(_ key: KeyPosition) -> CGPoint {
        let cx = key.x + key.w / 2, cy = key.y + key.h / 2
        let rx = key.rx ?? 0, ry = key.ry ?? 0, a = key.r * .pi / 180
        return CGPoint(x: rx + (cx-rx) * cos(a) - (cy-ry) * sin(a), y: ry + (cx-rx) * sin(a) + (cy-ry) * cos(a))
    }
    static func bounds(for geometry:[KeyPosition])->CGRect {
        geometry.reduce(CGRect.null) { result, key in
            let c = center(key), a = key.r * .pi / 180
            let width = abs(key.w * cos(a)) + abs(key.h * sin(a))
            let height = abs(key.w * sin(a)) + abs(key.h * cos(a))
            return result.union(CGRect(x:c.x-width/2, y:c.y-height/2, width:width, height:height))
        }
    }
    private var geometry:[KeyPosition] {KeyboardBlueprint.geometry(for:state.geometry,model:state.keyboardModel)}
    private var bounds:CGRect {KeyboardHousing.bounds(for:geometry,model:state.keyboardModel)}
    var body: some View {
        GeometryReader { proxy in
            let geometry=self.geometry
            let box = bounds
            let scale = min(proxy.size.width / max(box.width, 1), proxy.size.height / max(box.height, 1))
            let offset = CGPoint(x:(proxy.size.width-box.width*scale)/2, y:(proxy.size.height-box.height*scale)/2)
            let maximum = heatmap ? (state.heatmap.filter { $0.key.hasPrefix("\(layer):") }.values.max() ?? 1):1
            let pressedKeys=Set(state.pressed)
            let layerSpec=state.layout?.layers.first{$0.position==layer}
            let blueprint=KeyboardBlueprint.profile(for:geometry,model:state.keyboardModel)
            let gutter:CGFloat=blueprint == nil ? 5:0
            KeyboardHousing(geometry:geometry,bounds:box,scale:scale,offset:offset,model:state.keyboardModel)
            ForEach(geometry.indices.map{DisplayedKey(index:$0,id:keyIDs[$0] ?? $0)}) { entry in
                let index=entry.index
                let key=geometry[index]
                let resolved=state.layout?.displayKey(layer:layer,index:index)
                let spec=resolved?.key
                let inherited=resolved?.inherited == true
                let custom=layerSpec?.keys[safe:index]?.customLabel.flatMap{$0.isEmpty ? nil:$0} ?? spec?.customLabel.flatMap{$0.isEmpty ? nil:$0}
                let label = custom ?? spec?.label ?? "\(key.row):\(key.col)"
                let pressed = pressedKeys.contains(key.identity)
                let count = state.heatmap["\(layer):\(key.identity)"] ?? 0
                let intensity = maximum > 0 ? Double(count) / Double(maximum) : 0
                let c = Self.center(key)
                let orange=KeyboardHousing.orangeKey(index,geometry:geometry)
                let shape=KeycapOutline(blueprint:blueprint?.keyPathsLocal[safe:index]?.path)
                let help=(spec?.actionSummary ?? "Matrix row \(key.row), column \(key.col)") + (inherited ? "\nInherited from the base layer":"")
                let hex=showLighting ? layerSpec?.keys[safe:index]?.glowColor ?? layerSpec?.color:nil
                let lighting:(face:Color,ink:Color)?=hex.map{Theme.keyLighting($0,inherited:inherited)}
                let ink:Color=pressed ? Theme.ink : lighting?.ink ?? (orange ? Theme.ink:inherited ? Color.primary.opacity(0.62):Color.primary)
                let faces:[Color]=pressed ? [Theme.apricot,Theme.apricot] : lighting.map{[$0.face,$0.face]} ?? (orange ? [Theme.color("#FF935F"),Theme.color("#F27645")]:inherited ? [Theme.keyFace.opacity(0.72),Theme.plate]:[Theme.keyFace,Theme.keyShade])
                let selected=selection == index || highlightedKeys.contains(index)
                let outline:Color=selected ? (lighting == nil && !orange ? Theme.action:ink):Color.white.opacity(0.12)
                let shadow:Color=lighting?.face.opacity(inherited ? 0.28:0.6) ?? Color.black.opacity(0.1)
                let radius:CGFloat=lighting == nil ? 1:min(8,scale*0.13)
                let marker=InheritanceMarker(inherited:inherited,size:scale,ink:lighting == nil ? nil:ink)
                Button { selection = selection == index ? nil : index } label: {
                    VStack(spacing: 3) {
                        if let spec {
                            KeycapLegends(spec:spec,custom:custom,unit:scale)
                        } else {Text(label)}
                        if heatmap { Text(count.formatted()).font(.system(size: min(10, scale * 0.20))).monospacedDigit() }
                    }
                    .font(.system(size:min(19,scale*0.29),weight:pressed ? .semibold:.regular))
                    .frame(maxWidth:orange ? max(1,key.w*scale*0.76):nil)
                    .offset(x:orange ? key.w*scale*(index<geometry.count/2 ? -0.06:0.06):0)
                    .padding(4)
                    .frame(width: max(1,key.w*scale-gutter), height:max(1,key.h*scale-gutter))
                    .foregroundStyle(ink)
                    .background {
                        shape.fill(Theme.keySide)
                        shape.fill(LinearGradient(colors:faces,startPoint:.top,endPoint:.bottom)).padding(.bottom,min(3,scale*0.05))
                        if heatmap && count > 0 {shape.fill(Theme.apricot.opacity(0.08+intensity*0.20))}
                    }
                    .overlay(shape.stroke(outline,lineWidth:selected ? 2:0.5))
                    .overlay(alignment:.topTrailing){marker}
                    .shadow(color:shadow,radius:radius,y:lighting == nil ? 3:2)
                    .contentShape(shape)
                }
                .buttonStyle(.plain)
                .rotationEffect(.degrees(key.r))
                .position(x:offset.x+(c.x-box.minX)*scale, y:offset.y+(c.y-box.minY)*scale)
                .accessibilityLabel("\(label.isEmpty ? "No action":label), row \(key.row), column \(key.col)\(inherited ? ", transparent, inherits the base layer":"")\(pressed ? ", pressed" : "")\(heatmap ? ", \(count) presses" : "")\(hex.map{", lighting \($0)"} ?? "")")
                .accessibilityAddTraits(selection == index ? .isSelected:[])
                .help(help)
            }
            ForEach(LayoutNavigator.placements(layout:state.layout,geometry:geometry,includeEmpty:openNavigator != nil)) {navigator in
                LayoutNavigatorView(navigator:navigator,open:openNavigator,model:navigatorModel,layout:state.layout)
                    .frame(width:navigator.frame.width*scale,height:navigator.frame.height*scale)
                    .position(x:offset.x+(navigator.frame.midX-box.minX)*scale,y:offset.y+(navigator.frame.midY-box.minY)*scale)
            }
        }
        .aspectRatio(max(bounds.width,1)/max(bounds.height,1),contentMode:.fit)
        .frame(maxWidth:.infinity)
    }
}
struct KeycapOutline:Shape {
    var blueprint:Path? = nil
    var cornerRadius:CGFloat=6
    func path(in rect:CGRect)->Path {
        guard let blueprint else{return Path(roundedRect:rect,cornerRadius:cornerRadius)}
        return blueprint.applying(CGAffineTransform(a:rect.width,b:0,c:0,d:rect.height,tx:rect.minX,ty:rect.minY))
    }
}
private struct KeycapLegends:View {
    let spec:KeySpec
    let custom:String?
    let unit:CGFloat
    var body:some View {
        let actions=spec.actions
        if actions.count<=2 {
            if let custom {Text(custom).lineLimit(2).minimumScaleFactor(0.6)}
            else if let first=actions.first {
                ActionLegend(action:first.action,fallback:first.action.label)
                    .font(.system(size:first.action.modifierGlyphs.count>2 ? 10:first.action.modifierGlyphs.count>1 ? min(14,unit*0.20):min(19,unit*0.29)))
                if first.stage != .tap {Text(first.stage.shortTitle).font(.system(size:8))}
            }
            if actions.count==2 {
                VStack(spacing:1) {
                    ActionLegend(action:actions[1].action,fallback:actions[1].action.label).font(.system(size:actions[1].action.modifierGlyphs.count>2 ? 10:min(13,unit*0.19)))
                    Text(actions[1].stage.shortTitle.lowercased()).font(.system(size:7))
                }.opacity(0.85)
            }
        } else {
            VStack(alignment:.leading,spacing:2) {
                if let custom {Text(custom).font(.system(size:9,weight:.medium)).lineLimit(1)}
                ForEach(actions,id:\.stage) {entry in
                    HStack(spacing:3) {
                        Text(stage(entry.stage)).font(.system(size:7,weight:.medium)).opacity(0.65).frame(width:22,alignment:.leading)
                        ActionLegend(action:entry.action,fallback:entry.action.label).font(.system(size:entry.action.modifierGlyphs.count>2 ? 10:min(12,unit*0.12)))
                    }
                }
            }
        }
    }
    private func stage(_ stage:ActionStage)->String {switch stage {case .tap:"Tap";case .hold:"Hold";case .doubleTap:"2×";case .tapHold:"1×H";case .tripleTap:"3×";case .tripleHold:"2×H"}}
}
private struct DisplayedKey:Identifiable {let index:Int,id:Int}
private struct InheritanceMarker:View {
    let inherited:Bool
    let size:CGFloat
    var ink:Color? = nil
    var body:some View {if inherited {Image(systemName:"arrow.down.right").font(.system(size:min(CGFloat(8),size*0.16),weight:.medium)).foregroundStyle(ink ?? Color.secondary).padding(3).accessibilityHidden(true)}}
}

struct ActionLegend:View {
    let action:KeyAction?
    var fallback=""
    var body:some View {
        HStack(spacing:2) {
            ForEach(Array((action?.modifierGlyphs ?? []).enumerated()),id:\.offset) {_,modifier in ModifierIcon(modifier:modifier)}
            if action?.code=="KG_SEQUENCE",action?.label != "Macro" {Text(action?.label ?? "Macro").lineLimit(2).minimumScaleFactor(0.6)}
            else if let modifier=KeyModifier(action?.chord.1 ?? "") {ModifierIcon(modifier:modifier)}
            else if let symbol=action?.symbol {Image(systemName:symbol);if let layer=action?.targetLayer {Text("\(layer)")}}
            else {Text(action?.chord.0.isEmpty == false ? KeyAction(code:action?.chord.1,layer:nil,description:nil).label:(fallback.isEmpty ? " ":fallback)).lineLimit(2).minimumScaleFactor(0.6)}
        }.accessibilityElement(children:.ignore).accessibilityLabel(action?.accessibleLabel ?? fallback)
    }
}
private struct ModifierIcon:View {
    let modifier:KeyModifier
    var body:some View {
        HStack(alignment:.firstTextBaseline,spacing:0) {
            Image(systemName:modifier.symbol)
            Text(modifier.side).font(.system(size:6,weight:.bold)).baselineOffset(-3)
        }.fixedSize()
    }
}
