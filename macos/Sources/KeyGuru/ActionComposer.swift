import SwiftUI

struct ActionComposer:View {
    let title:String
    let code:String
    let steps:[MacroStep]?
    var macroLabel=""
    let catalog:[KeyCatalogItem]
    let layers:[KeyboardLayer]
    @State var startWithMacro:Bool
    let save:(String,[MacroStep]?,String) async -> String?
    @State private var draftSteps:[MacroStep]=[]
    @State private var draftLabel=""
    @State private var error:String?
    @State private var saving=false
    var body:some View {
        VStack(spacing:0) {
            HStack(spacing:16) {
                Text(title).font(.title3.weight(.semibold))
                Spacer()
                Picker("Action type",selection:$startWithMacro){Label("Key / Shortcut",systemImage:"keyboard").tag(false);Label("Macro",systemImage:"list.number").tag(true)}.pickerStyle(.segmented).labelsHidden().frame(width:260)
            }.padding(.horizontal,24).padding(.top,24).padding(.bottom,16).fixedSize(horizontal:false,vertical:true)
            if let error {Label(error,systemImage:"exclamationmark.triangle").foregroundStyle(.red).font(.callout).textSelection(.enabled).padding(.horizontal,24).padding(.top,12)}
            if startWithMacro {
                SequenceEditor(steps:$draftSteps,name:$draftLabel,catalog:catalog,layers:layers){steps in
                    saving=true;defer{saving=false}
                    return await save("",steps,draftLabel)
                }
            } else {
                ActionPicker(catalog:catalog,layers:layers,initialCode:code,actionTitle:title,showsTitle:false){value in saving=true;Task{error=await save(value,nil,"");saving=false}}
            }
        }.frame(width:640,height:540).background(Theme.canvas).presentationBackground(Theme.canvas).tint(Theme.action)
        .onAppear{draftSteps=steps ?? [MacroStep(code:"KC_A")];draftLabel=macroLabel}.disabled(saving)
    }
}
