import SwiftUI

struct NavigatorView:View {
    @ObservedObject var model:ServiceModel
    let openStudio:()->Void
    private var state:NavigatorState? {model.state?.navigator}
    var body:some View {
        ScrollView {
            VStack(alignment:.leading,spacing:22) {
                HStack {VStack(alignment:.leading,spacing:5){Text("Navigator").font(.system(size:26,weight:.semibold,design:.rounded));Text("Test movement, scrolling, and clicks.").foregroundStyle(.secondary)};Spacer();Button("Configure Navigator…",action:openStudio)}
                HStack(spacing:24) {ForEach(["left","right"],id:\.self){side in
                    let nav=model.state?.layout?.navigators?[side]?.object ?? [:]
                    VStack(alignment:.leading,spacing:8) {Image(systemName:nav["kind"]?.string=="trackpad" ? "rectangle.and.hand.point.up.left.fill":"computermouse").font(.largeTitle).foregroundStyle(Theme.action);Text("\(side.capitalized) · \(nav["kind"]?.string?.capitalized ?? "Unassigned")").font(.headline)}.frame(maxWidth:.infinity,alignment:.leading)
                }}
                if model.state?.layout?.navigators?.values.contains(where:{$0.object["kind"]?.string=="trackpad"}) == true {NavigatorCompanionLink()}
                Text("Assignments come from the loaded layout. A pointing interface alone cannot confirm whether an accessory is physically attached.").font(.callout).foregroundStyle(.secondary)
                Divider()
                HStack {Text("Live pointing reports").font(.headline);Spacer();Button(state?.tracking == true ? "Stop Tracking":"Start Tracking"){Task{await model.perform(["op":"track_navigator","enabled":state?.tracking != true])}}.disabled(model.busy)}
                if let error=state?.error {Label(error,systemImage:"exclamationmark.triangle").textSelection(.enabled)}
                if state?.tracking == true {
                    PointerTrail(points:state?.trail ?? []).frame(height:240).background(Theme.plate,in:RoundedRectangle(cornerRadius:18))
                    Grid(alignment:.leading,horizontalSpacing:28,verticalSpacing:12) {
                        GridRow {Text("Horizontal / vertical motion");Text("\(state?.x ?? 0) / \(state?.y ?? 0)").monospacedDigit()}
                        GridRow {Text("Horizontal / vertical scroll");Text("\(state?.scrollX ?? 0) / \(state?.scrollY ?? 0)").monospacedDigit()}
                        GridRow {Text("Pressed buttons");Text(state?.buttons.map(String.init).joined(separator:", ").nilIfEmpty ?? "None")}
                        GridRow {Text("Touch contacts");Text("\(state?.contacts ?? 0)").monospacedDigit()}
                        GridRow {Text("Pointing interfaces");Text("\(state?.interfaces ?? 0)").monospacedDigit()}
                    }.font(.callout)
                    if state?.interfaces==0 {Text("Waiting for this keyboard’s mouse or trackpad interface.").foregroundStyle(.secondary)}
                } else {
                    Label("Move, scroll, and test clicks here.",systemImage:"cursorarrow.motionlines").font(.title3).padding(.vertical,24)
                }
                Text("Only pointing reports from the connected ZSA keyboard are read. Mouse-key actions are included. Motion uses raw HID units; macOS may apply its own acceleration and gestures. Tracking stays in memory and clears when stopped or disconnected.").font(.callout).foregroundStyle(.secondary)
                if state?.error != nil {Link("Open Input Monitoring Settings",destination:URL(string:"x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")!)}
            }.padding(28)
        }
    }
}
struct PointerTrail:View {
    let points:[[Double]]
    var body:some View {
        Canvas {context,size in
            let points=points.filter{$0.count==2}
            let xs=points.map{$0[0]},ys=points.map{$0[1]}
            let minX=xs.min() ?? 0,minY=ys.min() ?? 0
            let width=max(100,(xs.max() ?? 0)-minX),height=max(100,(ys.max() ?? 0)-minY)
            let scale=min((size.width-40)/width,(size.height-40)/height)
            var path=Path()
            for (i,p) in points.enumerated(){let position=CGPoint(x:(size.width-width*scale)/2+(p[0]-minX)*scale,y:(size.height-height*scale)/2+(p[1]-minY)*scale);if i==0{path.move(to:position)}else{path.addLine(to:position)}}
            context.stroke(path,with:.color(Theme.action),style:StrokeStyle(lineWidth:2,lineCap:.round,lineJoin:.round))
            if let point=points.last {let c=CGPoint(x:(size.width-width*scale)/2+(point[0]-minX)*scale,y:(size.height-height*scale)/2+(point[1]-minY)*scale);context.fill(Path(ellipseIn:CGRect(x:c.x-4,y:c.y-4,width:8,height:8)),with:.color(Theme.action))}
        }.accessibilityLabel(points.isEmpty ? "Waiting for pointing movement":"Recent pointing movement trail")
    }
}
private extension String {var nilIfEmpty:String? {isEmpty ? nil:self}}
