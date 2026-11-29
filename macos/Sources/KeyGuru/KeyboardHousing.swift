import SwiftUI

// Blueprint coordinates use 19.05 mm units without snapping measured positions to a grid.
struct KeyboardHousing:View {
    let geometry:[KeyPosition]
    let bounds:CGRect
    let scale:CGFloat
    let offset:CGPoint
    var model:String? = nil
    @Environment(\.colorScheme) private var scheme

    static func paths(for geometry:[KeyPosition],model:String? = nil)->[Path] {
        if let blueprint=KeyboardBlueprint.profile(for:geometry,model:model) {return blueprint.casePaths.map(\.path)}
        // shortcut: Planck's published dimensions are known; its corner profile awaits a manufacturer drawing.
        if geometry.count==47 {
            let width=234/19.05,height=82/19.05
            return [Path(roundedRect:CGRect(x:(12-width)/2,y:(4-height)/2,width:width,height:height),cornerRadius:0.18)]
        }
        return []
    }
    static func bounds(for geometry:[KeyPosition],model:String? = nil)->CGRect {
        let calibrated=KeyboardBlueprint.geometry(for:geometry,model:model)
        return paths(for:calibrated,model:model).reduce(KeyboardView.bounds(for:calibrated)){$0.union($1.boundingRect)}.insetBy(dx:-0.12,dy:-0.12)
    }
    static func orangeKey(_ index:Int,geometry:[KeyPosition])->Bool {geometry.count==72 && [32,63].contains(index)}
    var body:some View {
        Canvas {context,_ in
            let transform=CGAffineTransform(a:scale,b:0,c:0,d:scale,tx:offset.x-bounds.minX*scale,ty:offset.y-bounds.minY*scale)
            for path in Self.paths(for:geometry,model:model) {
                let path=path.applying(transform)
                let face=scheme == .dark ? Color(red:0.075,green:0.12,blue:0.13):Color(red:0.86,green:0.88,blue:0.86)
                context.fill(path,with:.color(face))
                context.stroke(path,with:.color(scheme == .dark ? .white.opacity(0.20):.black.opacity(0.22)),lineWidth:1)
            }
            for detail in KeyboardBlueprint.profile(for:geometry,model:model)?.detailPaths ?? [] {
                context.stroke(detail.path.applying(transform),with:.color(.secondary.opacity(0.55)),lineWidth:0.7)
            }
        }.allowsHitTesting(false).accessibilityHidden(true)
    }
}

struct KeyboardCanvas:View {
    let state:KeyboardState
    let layer:Int
    var heatmap=false
    var showLighting=false
    var highlightedKeys:Set<Int>=[]
    var scrollFocusKeys:Set<Int>? = nil
    var keyIDs:[Int:Int]=[:]
    var openNavigator:((String)->Void)? = nil
    var navigatorModel:ServiceModel? = nil
    @Binding var selection:Int?
    static func minimumUnit(for keys:[KeySpec])->CGFloat {
        let count=keys.map(\.actionCount).max() ?? 1
        let chord=keys.flatMap(\.actions).map{$0.action.modifierGlyphs.count}.max() ?? 0
        let actionSize:CGFloat=count>4 ? 144:count>2 ? 112:64
        let chordSize:CGFloat=chord>2 ? (count>2 ? 112:88)+CGFloat(max(0,chord-4))*16:64
        return max(actionSize,chordSize)
    }
    static func minimumUnit(for layout:KeyboardLayout?,layer:Int)->CGFloat {
        let indices=layout?.layers.first{$0.position==layer}?.keys.indices ?? 0..<0
        return minimumUnit(for:indices.compactMap{layout?.displayKey(layer:layer,index:$0).key})
    }
    static func scrollFocusX(for keys:Set<Int>,geometry:[KeyPosition],unit:CGFloat,model:String? = nil)->CGFloat? {
        let geometry=KeyboardBlueprint.geometry(for:geometry,model:model)
        let selected=keys.compactMap{geometry[safe:$0]}
        guard !selected.isEmpty else{return nil}
        return (KeyboardView.bounds(for:selected).midX-KeyboardHousing.bounds(for:geometry,model:model).minX)*unit
    }
    private struct ScrollFocus:Hashable {
        let keys:Set<Int>?,point:CGFloat?,width:CGFloat,viewportWidth:CGFloat
    }
    private var keyboard:some View {KeyboardView(state:state,layer:layer,heatmap:heatmap,showLighting:showLighting,highlightedKeys:highlightedKeys,keyIDs:keyIDs,openNavigator:openNavigator,navigatorModel:navigatorModel,selection:$selection)}
    var body:some View {
        let bounds=KeyboardHousing.bounds(for:state.geometry,model:state.keyboardModel)
        let unit=Self.minimumUnit(for:state.layout,layer:layer)+(heatmap ? 12:0),width=bounds.width*unit,height=bounds.height*unit
        let focusX=scrollFocusKeys.flatMap{Self.scrollFocusX(for:$0,geometry:state.geometry,unit:unit,model:state.keyboardModel)}
        ViewThatFits(in:.horizontal) {
            keyboard.frame(minWidth:width)
            GeometryReader {viewport in
                ScrollViewReader {scroll in
                    ScrollView(.horizontal) {
                        keyboard.frame(width:width,height:height)
                            .overlay {
                                if let focusX {
                                    HStack(spacing:0) {
                                        Color.clear.frame(width:max(0,focusX-0.5))
                                        Color.clear.frame(width:1,height:1).id("keyboard-focus")
                                        Spacer(minLength:0)
                                    }.allowsHitTesting(false).accessibilityHidden(true)
                                }
                            }.padding(.bottom,10)
                    }
                    .task(id:ScrollFocus(keys:scrollFocusKeys,point:focusX,width:width,viewportWidth:viewport.size.width)) {
                        if focusX != nil {scroll.scrollTo("keyboard-focus",anchor:.center)}
                    }
                }
            }.frame(height:height+10)
        }
    }
}
