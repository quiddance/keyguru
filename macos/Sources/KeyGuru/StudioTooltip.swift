import AppKit
import SwiftUI

struct StudioToolIcon:View {
    let symbol:String
    var badge:Color? = nil
    var active=false
    var body:some View {
        Image(systemName:symbol).font(.system(size:14,weight:.medium))
            .frame(width:32,height:32).foregroundStyle(Theme.action)
            .background(Theme.plate.opacity(active ? 1:0.55),in:RoundedRectangle(cornerRadius:8))
            .overlay(RoundedRectangle(cornerRadius:8).strokeBorder(active ? Theme.action:.clear,lineWidth:1))
            .overlay(alignment:.bottomTrailing) {
                if let badge {Circle().fill(badge).frame(width:8,height:8).overlay(Circle().strokeBorder(Theme.canvas,lineWidth:1)).padding(3)}
            }.accessibilityHidden(true)
    }
}

struct StudioTooltipItem {
    let title:String,detail:String
    let anchor:Anchor<CGRect>
    let hovered:Bool
}
struct StudioTooltipPreference:PreferenceKey {
    static var defaultValue:[StudioTooltipItem] {[]}
    static func reduce(value:inout [StudioTooltipItem],nextValue:()->[StudioTooltipItem]) {value += nextValue()}
}
private struct StudioTooltip:ViewModifier {
    let title:String,detail:String
    @State private var hovered=false
    @State private var visible=false
    @State private var blocked=false
    @State private var pending:Task<Void,Never>?
    @FocusState private var focused:Bool
    private var requested:Bool {(hovered || focused) && !blocked}
    func body(content:Content)->some View {
        let isVisible=visible
        return content.focused($focused)
            .accessibilityLabel(title).accessibilityHint(detail)
            .onHover{inside in hovered=inside;blocked=false}
            .onChange(of:focused){_,isFocused in if !isFocused && !hovered {blocked=false}}
            .onChange(of:requested,initial:true){_,show in
                pending?.cancel();visible=false
                guard show else{return}
                pending=Task { @MainActor in
                    do {try await Task.sleep(for:.milliseconds(400))}catch{return}
                    guard !Task.isCancelled else{return};visible=true
                }
            }
            .onDisappear{pending?.cancel()}
            .onReceive(NotificationCenter.default.publisher(for:NSMenu.didBeginTrackingNotification)){_ in blocked=true;visible=false}
            .anchorPreference(key:StudioTooltipPreference.self,value:.bounds) {anchor in
                isVisible ? [StudioTooltipItem(title:title,detail:detail,anchor:anchor,hovered:hovered)]:[]
            }
    }
}
extension View {
    func studioTooltip(_ title:String,_ detail:String)->some View {modifier(StudioTooltip(title:title,detail:detail))}
}

struct StudioTooltipOverlay:View {
    let items:[StudioTooltipItem]
    var body:some View {
        GeometryReader {proxy in
            if let item=items.last(where:{$0.hovered}) ?? items.last {
                let frame=StudioTooltipGeometry.frame(for:proxy[item.anchor],in:proxy.size)
                VStack(alignment:.leading,spacing:4) {
                    Text(item.title).font(.callout.weight(.semibold)).lineLimit(1)
                    Text(item.detail).font(.caption).foregroundStyle(.secondary).lineLimit(2).fixedSize(horizontal:false,vertical:true)
                }.padding(10).frame(width:frame.width,height:frame.height,alignment:.leading)
                    .foregroundStyle(.primary).background(Theme.sidebar,in:RoundedRectangle(cornerRadius:8))
                    .shadow(color:.black.opacity(0.2),radius:8,y:4)
                    .position(x:frame.midX,y:frame.midY)
            }
        }.allowsHitTesting(false).accessibilityHidden(true)
    }
}
enum StudioTooltipGeometry {
    static func frame(for anchor:CGRect,in container:CGSize)->CGRect {
        let width=min(236,max(0,container.width-16)),height=min(70,max(0,container.height-16))
        let x=min(max(8,anchor.midX-width/2),max(8,container.width-width-8))
        let below=anchor.maxY+8
        let y=below+height<=container.height-8 ? below:anchor.minY-height-8
        return CGRect(x:x,y:min(max(8,y),max(8,container.height-height-8)),width:width,height:height)
    }
}
