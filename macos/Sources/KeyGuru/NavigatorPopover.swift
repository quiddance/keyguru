import AppKit
import SwiftUI

struct NavigatorPopover:View {
    @ObservedObject var model:ServiceModel
    let layout:KeyboardLayout
    let side:String
    let advanced:()->Void
    @State private var saveError:String?
    private var draft:EditorDocument? {Self.editableDraft(model.draft ?? model.reply?.draft,identity:layout.identity)}
    private var current:KeyboardLayout {draft?.document.layout ?? layout}
    private var nav:[String:JSONValue] {current.navigators?[side]?.object ?? [:]}
    private var kind:String? {nav["kind"]?.string}
    private var editable:Bool {draft != nil && model.running && !model.busy && !model.jobActive}

    static func editableDraft(_ draft:EditorDocument?,identity:String)->EditorDocument? {
        draft?.document.layout.identity==identity ? draft:nil
    }
    static func changing(_ nav:[String:JSONValue],key:String,value:JSONValue)->[String:JSONValue] {
        var next=nav;next[key]=value;return next
    }
    static func scrollSpeed(in nav:[String:JSONValue])->Int {101-(nav["scrollSensitivity"]?.int ?? 50)}
    private func canAssign(_ kind:String)->Bool {LayoutNavigator.canAssign(kind,side:side,layout:current)}
    private var otherSide:String {side=="left" ? "right":"left"}

    var body:some View {
        VStack(alignment:.leading,spacing:18) {
            HStack(spacing:12) {
                if let kind {artwork(kind,size:42).accessibilityHidden(true)}
                VStack(alignment:.leading,spacing:4) {
                    Text(kind==nil ? "Add a Navigator":kind=="trackball" ? "Trackball":"Trackpad").font(.system(.title3,design:.rounded,weight:.semibold))
                    Text("\(side.capitalized) side").font(.callout).foregroundStyle(.secondary)
                }
                Spacer(minLength:0)
                if kind != nil {
                    Menu {
                        let replacement=kind=="trackball" ? "trackpad":"trackball"
                        Button("Change to \(replacement.capitalized)"){change("kind",.string(replacement))}
                            .disabled(!canAssign(replacement)).help(canAssign(replacement) ? "Change device type":"Already assigned to the \(otherSide) side")
                        Divider()
                        Button("Remove Navigator",role:.destructive){send(["op":"set_navigator","side":side,"value":NSNull()])}
                    } label:{Image(systemName:"ellipsis.circle")}
                        .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize().accessibilityLabel("Navigator actions").disabled(!editable)
                }
            }
            if kind==nil {
                Text("Choose the device attached to this side.").font(.callout).foregroundStyle(.secondary)
                HStack(spacing:12) {ForEach(["trackball","trackpad"],id:\.self){kind in
                    Button {change("kind",.string(kind))} label:{
                        VStack(spacing:9) {
                            artwork(kind,size:48)
                            Text(kind.capitalized).font(.body.weight(.medium))
                            Text(canAssign(kind) ? " ":"Already on \(otherSide)").font(.caption).foregroundStyle(.secondary)
                        }.frame(maxWidth:.infinity).padding(.vertical,10)
                    }.buttonStyle(.bordered).disabled(!canAssign(kind))
                        .accessibilityLabel("Add \(side) Navigator \(kind)\(canAssign(kind) ? "":", already assigned to the \(otherSide) side")")
                }}.disabled(!editable)
            } else {
                if kind=="trackball" {
                    number("Pointer sensitivity",value:nav["sensitivity"]?.int ?? 40,range:1...125,defaultValue:40){change("sensitivity",.number(Double($0)))}
                    number("Scroll speed",value:Self.scrollSpeed(in:nav),range:1...100,defaultValue:51){change("scrollSensitivity",.number(Double(101-$0)))}
                } else {
                    NavigatorCompanionLink()
                }
                Divider()
                VStack(alignment:.leading,spacing:8) {
                    Text("Mouse layer").font(.body.weight(.medium))
                    Picker("Activate on movement",selection:Binding(get:{current.layers.first{$0.automouse==true}?.position ?? -1},set:{layer in send(["op":"set_automouse_layer","layer":max(0,layer),"enabled":layer>=0])})) {
                        Text("None").tag(-1)
                        ForEach(current.layers){Text($0.name).tag($0.position)}
                    }.labelsHidden().disabled(!editable)
                    Text("Moving the Navigator activates this layer. Applies across the layout.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                }
            }
            if let saveError {Label(saveError,systemImage:"exclamationmark.triangle").font(.callout).foregroundStyle(.red).fixedSize(horizontal:false,vertical:true)}
            if draft==nil {
                Text("Open this layout in Layout Studio to edit it. Your current draft will stay intact.").font(.callout).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
            }
            Divider()
            HStack(alignment:.center,spacing:12) {
                Text(model.busy ? "Saving…":"Build and flash to apply layout changes.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                Spacer(minLength:0)
                Button(draft==nil ? "Layout Studio…":"Advanced…",action:advanced).buttonStyle(.link).foregroundStyle(Theme.action).disabled(model.busy)
            }
        }.padding(20).frame(width:352).background(Theme.canvas).foregroundStyle(.primary).tint(Theme.action)
    }
    private func artwork(_ kind:String,size:CGFloat)->some View {
        NavigatorAccessory(navigator:LayoutNavigator(side:side,kind:kind,frame:.zero),showsTitle:false).frame(width:size,height:size)
    }
    private func number(_ title:String,value:Int,range:ClosedRange<Int>,defaultValue:Int,save:@escaping (Int)->Void)->some View {
        VStack(alignment:.leading,spacing:8) {
            Text(title).font(.body.weight(.medium))
            NumericSettingInput(title:title,value:value,range:range,defaultValue:defaultValue,save:save).disabled(!editable)
        }
    }
    private func change(_ key:String,_ value:JSONValue) {
        guard key=="kind" || kind != nil else{return}
        if key=="kind",let kind=value.string,!canAssign(kind) {return}
        send(["op":"set_navigator","side":side,"value":Self.changing(nav,key:key,value:value).mapValues(\.value)])
    }
    private func send(_ request:[String:Any]) {
        guard editable else{return}
        Task {saveError=nil;await model.perform(request);saveError=model.error}
    }
}
