import SwiftUI

struct NumericSettingInput:View {
    let title:String
    let value:Int
    let range:ClosedRange<Int>
    var unit=""
    var defaultValue:Int? = nil
    var usesSlider=true
    let save:(Int)->Void
    @State private var edit=NumericSettingEdit()
    @State private var dragging=false
    @State private var adjustment:Task<Void,Never>?
    @FocusState private var focused:Bool
    private var number:Int? {edit.number(in:range)}
    private var adjustmentBinding:Binding<Double> {
        Binding(get:{Double(number ?? min(range.upperBound,max(range.lowerBound,value)))},set:{newValue in
            edit.text=String(Int(newValue.rounded()))
            adjustment?.cancel();adjustment=nil
            if !dragging {
                adjustment=Task {@MainActor in
                    do {try await Task.sleep(for:.milliseconds(250))}catch{return}
                    adjustment=nil;commit()
                }
            }
        })
    }
    var body:some View {
        VStack(alignment:.leading,spacing:6) {
            HStack(spacing:10) {
                if usesSlider {
                    // A continuous track avoids thousands of macOS tick labels; the binding rounds to integers.
                    Slider(value:adjustmentBinding,in:Double(range.lowerBound)...Double(range.upperBound),onEditingChanged:{editing in
                        dragging=editing
                        adjustment?.cancel();adjustment=nil
                        if !editing {commit()}
                    }){Text(title)}.labelsHidden().accessibilityValue("\(number ?? value)\(unit.isEmpty ? "":" \(unit)")")
                }
                TextField(title,text:$edit.text).labelsHidden().textFieldStyle(.roundedBorder).multilineTextAlignment(.trailing)
                    .monospacedDigit().frame(width:76).focused($focused).onSubmit(commit).accessibilityLabel("\(title), exact value\(unit.isEmpty ? "":" in \(unit)")")
                if !unit.isEmpty {Text(unit).font(.callout).foregroundStyle(.secondary)}
                if !usesSlider {
                    Stepper(value:Binding(get:{Int(adjustmentBinding.wrappedValue)},set:{adjustmentBinding.wrappedValue=Double($0)}),in:range){Text(title)}.labelsHidden().fixedSize()
                    Spacer(minLength:0)
                }
            }
            if number==nil {Text("Enter \(range.lowerBound)–\(range.upperBound)\(unit.isEmpty ? "":" \(unit)").").font(.caption).foregroundStyle(.red)}
            Text("\(range.lowerBound)–\(range.upperBound)\(unit.isEmpty ? "":" \(unit)")\(defaultValue.map{" · Default \($0)\(unit.isEmpty ? "":" \(unit)")"} ?? "")").font(.caption).foregroundStyle(.secondary)
        }
        .onAppear{edit.replace(value)}
        .onChange(of:value){_,newValue in if !dragging && adjustment==nil {edit.replace(newValue)}}
        .onChange(of:focused){_,isFocused in if !isFocused {commit()}}
        .onDisappear{adjustment?.cancel();adjustment=nil;commit()}
    }
    private func commit() {
        adjustment?.cancel();adjustment=nil
        if let next=edit.takeChange(from:value,in:range) {save(next)}
    }
}

struct NumericSettingEdit {
    var text="" {didSet{if text != oldValue {submitted=nil}}}
    private var submitted:Int?
    func number(in range:ClosedRange<Int>)->Int? {Int(text).flatMap{range.contains($0) ? $0:nil}}
    mutating func replace(_ value:Int) {text=String(value);submitted=nil}
    mutating func takeChange(from current:Int,in range:ClosedRange<Int>)->Int? {
        guard let next=number(in:range),next != current,next != submitted else{return nil}
        submitted=next;return next
    }
}
