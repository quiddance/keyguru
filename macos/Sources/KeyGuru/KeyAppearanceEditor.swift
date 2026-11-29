import AppKit
import SwiftUI

struct EditableLabelField:View {
    let title:String
    @Binding var text:String
    @FocusState private var focused:Bool
    var body:some View {
        HStack(spacing:8) {
            TextField(title,text:$text).textFieldStyle(.roundedBorder).focused($focused)
            Button {focused=true;Task{@MainActor in await Task.yield();NSApp.orderFrontCharacterPalette(nil)}} label:{Image(systemName:"face.smiling")}.help("Emoji & Symbols").accessibilityLabel("Choose emoji for \(title.lowercased())")
        }.padding(4) // Keep native focus rings inside scroll-view clipping bounds.
    }
}

struct KeyAppearanceEditor:View {
    let label:String
    let color:String?
    let save:(String,String?) async -> String?
    @State private var text=""
    @State private var selectedColor=Theme.apricot
    @State private var useLayer=true
    @State private var saving=false
    @State private var error:String?
    @Environment(\.dismiss) private var dismiss
    var body:some View {
        VStack(alignment:.leading,spacing:16) {
            ScrollView {
                VStack(alignment:.leading,spacing:16) {
                    VStack(alignment:.leading,spacing:8) {
                        Text("Key appearance").font(.headline)
                        EditableLabelField(title:"Key label",text:$text)
                        Text("Text or emoji. Leave empty to show the assigned action.").font(.caption).foregroundStyle(.secondary)
                    }
                    Divider()
                    Toggle("Use the layer’s color",isOn:$useLayer)
                    InlineColorPicker("Individual key color",selection:$selectedColor).disabled(useLayer)
                    if let error {Text(error).font(.callout).foregroundStyle(.red).fixedSize(horizontal:false,vertical:true)}
                }
            }
            Divider()
            HStack {Button("Cancel"){dismiss()}.keyboardShortcut(.cancelAction);Spacer();Button("Save"){saving=true;Task{error=await save(text,useLayer ? nil:Theme.hex(selectedColor));saving=false;if error==nil{dismiss()}}}.buttonStyle(.borderedProminent).tint(Theme.actionFill).foregroundStyle(.white).keyboardShortcut(.defaultAction)}
        }.padding(24).frame(width:380,height:520).disabled(saving).onAppear{text=label;useLayer=color==nil;selectedColor=Theme.color(color ?? "#FFAE64")}
    }
}
