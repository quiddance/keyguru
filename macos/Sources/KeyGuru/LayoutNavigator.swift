import SwiftUI

struct LayoutNavigator:Identifiable {
    let side:String
    let kind:String?
    let frame:CGRect
    var id:String {side}
    var title:String {kind == "trackball" ? "Trackball":kind == "trackpad" ? "Trackpad":"Add Navigator"}
    var accessibilityLabel:String {"\(kind == nil ? "Add":"Configure") \(side) Navigator\(kind.map{" \($0)"} ?? "")"}
    static func canAssign(_ kind:String,side:String,layout:KeyboardLayout)->Bool {
        layout.navigators?[side=="left" ? "right":"left"]?.object["kind"]?.string != kind
    }

    static func placements(layout:KeyboardLayout?,geometry:[KeyPosition],includeEmpty:Bool)->[Self] {
        guard let layout else {return []}
        let centers:[CGFloat],top:CGFloat
        switch geometry.count {
        case 52:centers=[7.12,8.88];top=1.75
        case 72:centers=[8.65,10.35];top=1.50
        case 76:centers=[8.95,13.05];top=1.10
        default:return []
        }
        return ["left","right"].enumerated().compactMap {index,side in
            let raw=layout.navigators?[side]?.object["kind"]?.string
            let kind=["trackball","trackpad"].contains(raw ?? "") ? raw:nil
            guard kind != nil || includeEmpty && geometry.count==52 else{return nil}
            return Self(side:side,kind:kind,frame:CGRect(x:centers[index]-0.8,y:top,width:1.6,height:2.12))
        }
    }
}

struct LayoutNavigatorView:View {
    let navigator:LayoutNavigator
    let open:((String)->Void)?
    var model:ServiceModel? = nil
    var layout:KeyboardLayout? = nil
    var showsTitle=true
    @State private var hovering=false
    @State private var showingSettings=false
    @FocusState private var focused:Bool

    var body:some View {
        Group {
            if let open {
                Button {if model != nil {showingSettings=true}else{open(navigator.side)}} label:{accessory}
                    .buttonStyle(.plain).focused($focused)
                    .onHover{hovering=$0}
                    .accessibilityLabel(navigator.accessibilityLabel)
                    .help("\(navigator.accessibilityLabel.capitalized). Open quick settings.")
                    .popover(isPresented:$showingSettings,attachmentAnchor:.point(UnitPoint(x:0.5,y:0.8/2.12)),arrowEdge:navigator.side=="left" ? .leading:.trailing) {
                        if let model,let layout {
                            NavigatorPopover(model:model,layout:layout,side:navigator.side) {
                                showingSettings=false;open(navigator.side)
                            }.presentationBackground(Theme.canvas)
                        }
                    }
            } else {accessory.accessibilityElement(children:.ignore).accessibilityLabel("\(navigator.side.capitalized) Navigator \(navigator.title)")}
        }
    }
    private var accessory:some View {NavigatorAccessory(navigator:navigator,hovering:hovering,focused:focused,showsTitle:showsTitle)}
}

struct NavigatorAccessory:View {
    let navigator:LayoutNavigator
    var hovering=false
    var focused=false
    var showsTitle=true
    @Environment(\.colorScheme) private var scheme
    var body:some View {
        GeometryReader {proxy in
            let size=proxy.size.width
            VStack(spacing:6) {
                ZStack {
                    if navigator.kind == nil {
                        Circle().stroke(Theme.action.opacity(hovering || focused ? 1:0.5),style:StrokeStyle(lineWidth:1.2,dash:[3,4])).padding(size*0.19)
                        Image(systemName:"plus").font(.system(size:max(14,size*0.20),weight:.medium)).foregroundStyle(Theme.action)
                    } else {
                        Circle().fill(Theme.keySide).shadow(color:.black.opacity(scheme == .dark ? 0.3:0.12),radius:2,y:3)
                        Circle().fill(Theme.keyShade).padding(3)
                        if navigator.kind == "trackball" {
                            Circle().fill(RadialGradient(colors:[Theme.color("#FFD1A1"),Theme.color("#FF935F"),Theme.color("#C64A28")],center:UnitPoint(x:0.32,y:0.24),startRadius:0,endRadius:size*0.82)).padding(7)
                                .overlay(Circle().stroke(.white.opacity(0.25),lineWidth:1).padding(7))
                        } else {
                            Circle().fill(Theme.plate).padding(7)
                                .overlay(Circle().stroke(Theme.keyFace.opacity(0.7),lineWidth:1).padding(9))
                            Image(systemName:"hand.draw").font(.system(size:size*0.27,weight:.light)).foregroundStyle(.secondary)
                        }
                        Circle().stroke(hovering || focused ? Theme.action:Color.primary.opacity(0.18),lineWidth:hovering || focused ? 2:0.7)
                    }
                }.frame(width:size,height:size)
                if showsTitle {Text(navigator.title).font(.system(size:11,weight:.medium)).foregroundStyle(hovering || focused ? Theme.action:Color.secondary).lineLimit(1).minimumScaleFactor(0.8)}
            }.frame(maxWidth:.infinity,alignment:.top)
        }.contentShape(Rectangle())
    }
}
