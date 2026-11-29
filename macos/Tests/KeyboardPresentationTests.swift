import SwiftUI
import AppKit
import XCTest
@testable import KeyGuru

final class KeyboardPresentationTests:XCTestCase {
    @MainActor func testComboFocusUsesCalibratedRotatedKeyBounds() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        let state=try XCTUnwrap(JSONDecoder().decode(ServiceReply.self,from:Data(contentsOf:url)).state)
        let geometry=KeyboardBlueprint.geometry(for:state.geometry)
        let selected=[geometry[24],geometry[50]]
        let expected=(KeyboardView.bounds(for:selected).midX-KeyboardHousing.bounds(for:geometry).minX)*64
        XCTAssertEqual(try XCTUnwrap(KeyboardCanvas.scrollFocusX(for:[24,50],geometry:state.geometry,unit:64)),expected,accuracy:0.00001)
        XCTAssertNil(KeyboardCanvas.scrollFocusX(for:[],geometry:state.geometry,unit:64))
        XCTAssertNil(KeyboardCanvas.scrollFocusX(for:[-1,999],geometry:state.geometry,unit:64))
    }
    @MainActor func testComboViewportCentersSelectionClampsAndAllowsManualScrolling() async throws {
        _ = NSApplication.shared
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        let state=try XCTUnwrap(JSONDecoder().decode(ServiceReply.self,from:Data(contentsOf:url)).state)
        let geometry=KeyboardBlueprint.geometry(for:state.geometry)
        let ordered=geometry.indices.sorted{KeyboardView.center(geometry[$0]).x<KeyboardView.center(geometry[$1]).x}
        func canvas(_ keys:Set<Int>)->KeyboardCanvas {KeyboardCanvas(state:state,layer:0,highlightedKeys:keys,scrollFocusKeys:keys,selection:.constant(nil))}
        let host=NSHostingView(rootView:canvas([]))
        let window=NSWindow(contentRect:NSRect(x:0,y:0,width:500,height:800),styleMask:.borderless,backing:.buffered,defer:false)
        window.contentView=host
        defer {window.contentView=nil}
        func scrollView(_ view:NSView)->NSScrollView? {
            if let scroll=view as? NSScrollView {return scroll}
            return view.subviews.lazy.compactMap{scrollView($0)}.first
        }
        let unit=KeyboardCanvas.minimumUnit(for:state.layout,layer:0)
        for keys:Set<Int> in [Set(ordered.prefix(2)),Set(ordered.suffix(2)),[24,50]] {
            host.rootView=canvas(keys);host.layoutSubtreeIfNeeded()
            try await Task.sleep(for:.milliseconds(100))
            let scroll=try XCTUnwrap(scrollView(host)),document=try XCTUnwrap(scroll.documentView)
            let focus=try XCTUnwrap(KeyboardCanvas.scrollFocusX(for:keys,geometry:state.geometry,unit:unit))
            let expected=min(max(0,focus-scroll.contentView.bounds.width/2),max(0,document.bounds.width-scroll.contentView.bounds.width))
            XCTAssertEqual(scroll.contentView.bounds.minX,expected,accuracy:1,"Keys: \(keys)")
        }
        let scroll=try XCTUnwrap(scrollView(host))
        scroll.contentView.scroll(to:.zero);scroll.reflectScrolledClipView(scroll.contentView)
        host.rootView=canvas([24,50]);host.layoutSubtreeIfNeeded()
        try await Task.sleep(for:.milliseconds(100))
        XCTAssertEqual(scroll.contentView.bounds.minX,0,accuracy:1,"Unchanged selection must not fight manual scrolling")
        window.setContentSize(NSSize(width:620,height:800));host.layoutSubtreeIfNeeded()
        try await Task.sleep(for:.milliseconds(100))
        let focus=try XCTUnwrap(KeyboardCanvas.scrollFocusX(for:[24,50],geometry:state.geometry,unit:unit))
        XCTAssertEqual(scroll.contentView.bounds.midX,focus,accuracy:1,"Resizing recenters the selected keys")
    }
    @MainActor func testEachKeyboardHasACaseThatContainsItsKeysAndPreservesItsCount() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"geometry",withExtension:"json",subdirectory:"Fixtures"))
        let models=try JSONDecoder().decode([String:[KeyPosition]].self,from:Data(contentsOf:url))
        for (model,count) in [("voyager",52),("wireless_voyager",52),("moonlander",72),("ergodox",76),("planck",47)] {
            let keys=try XCTUnwrap(models[model]);XCTAssertEqual(keys.count,count)
            let paths=KeyboardHousing.paths(for:keys,model:model),bounds=KeyboardHousing.bounds(for:keys,model:model)
            XCTAssertEqual(paths.count,count==47 ? 1:2)
            for key in keys {
                let center=KeyboardView.center(key)
                XCTAssertTrue(bounds.contains(center),"\(model) \(key.identity) is outside the drawing")
                XCTAssertTrue(paths.contains{$0.contains(center)},"\(model) \(key.identity) is outside its case")
            }
            XCTAssertEqual((0..<count).filter{KeyboardHousing.orangeKey($0,geometry:keys)}.count,model=="moonlander" ? 2:0)
        }
    }
    @MainActor func testNativeCapPathsReprojectOntoSourceAtEveryScale() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"geometry",withExtension:"json",subdirectory:"Fixtures"))
        let models=try JSONDecoder().decode([String:[KeyPosition]].self,from:Data(contentsOf:url))
        for model in ["voyager","wireless_voyager","moonlander","ergodox"] {
            let keys=try XCTUnwrap(models[model]),profile=try XCTUnwrap(KeyboardBlueprint.profile(for:keys,model:model))
            XCTAssertEqual(profile.keyPaths.count,keys.count)
            for unit:CGFloat in [32,64,112,160] {
                for (index,key) in keys.enumerated() {
                    XCTAssertEqual(key.identity,profile.geometry[index].identity)
                    let center=KeyboardView.center(key),a=key.r * .pi/180
                    let local=KeycapOutline(blueprint:profile.keyPathsLocal[index].path)
                        .path(in:CGRect(x:-key.w/2,y:-key.h/2,width:key.w,height:key.h))
                    let rendered=points(local.applying(CGAffineTransform(a:cos(a)*unit,b:sin(a)*unit,c:-sin(a)*unit,d:cos(a)*unit,tx:center.x*unit,ty:center.y*unit)))
                    let source=points(profile.keyPaths[index].path.applying(CGAffineTransform(scaleX:unit,y:unit)))
                    XCTAssertEqual(rendered.count,source.count)
                    for (actual,expected) in zip(rendered,source) {
                        XCTAssertEqual(actual.x,expected.x,accuracy:unit*0.00001,"\(model) key \(index) x")
                        XCTAssertEqual(actual.y,expected.y,accuracy:unit*0.00001,"\(model) key \(index) y")
                    }
                }
            }
        }
    }
    private func points(_ path:Path)->[CGPoint] {
        var result:[CGPoint]=[]
        path.cgPath.applyWithBlock {element in
            let item=element.pointee
            let count:Int
            switch item.type {case .moveToPoint,.addLineToPoint:count=1;case .addQuadCurveToPoint:count=2;case .addCurveToPoint:count=3;case .closeSubpath:count=0;@unknown default:count=0}
            result += (0..<count).map{item.points[$0]}
        }
        return result
    }
    @MainActor func testMeasuredAnglesAndPlanckDimensions() throws {
        let voyager=try XCTUnwrap(KeyboardBlueprint.all["voyager"]),ergodox=try XCTUnwrap(KeyboardBlueprint.all["ergodox"])
        XCTAssertEqual(voyager.geometry[24].r,28.56856,accuracy:0.00001)
        XCTAssertEqual(KeyboardView.center(voyager.geometry[24]).x,5.5964918,accuracy:0.000001)
        XCTAssertEqual(abs(ergodox.geometry[32].r),23.483,accuracy:0.01)
        let url=try XCTUnwrap(Bundle.module.url(forResource:"geometry",withExtension:"json",subdirectory:"Fixtures"))
        let models=try JSONDecoder().decode([String:[KeyPosition]].self,from:Data(contentsOf:url))
        let planck=try XCTUnwrap(models["planck"]),body=try XCTUnwrap(KeyboardHousing.paths(for:planck).first)
        XCTAssertEqual(body.boundingRect.width*19.05,234,accuracy:0.00001)
        XCTAssertEqual(body.boundingRect.height*19.05,82,accuracy:0.00001)
        XCTAssertNil(KeyboardBlueprint.profile(for:planck))
    }
    func testInvalidBlueprintCommandsAreRejected() {
        for json in [#"[["q",0,0]]"#,#"[["m",0,0,1]]"#,#"[["c",0,0]]"#] {
            XCTAssertThrowsError(try JSONDecoder().decode(BlueprintPath.self,from:Data(json.utf8)))
        }
    }
    @MainActor func testOlderServiceCoordinatesDoNotOverrideCalibratedPresentation() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"geometry",withExtension:"json",subdirectory:"Fixtures"))
        let models=try JSONSerialization.jsonObject(with:Data(contentsOf:url)) as! [String:[[String:Any]]]
        var legacy=try XCTUnwrap(models["voyager"])
        legacy[24]["x"]=5;legacy[24]["y"]=4.8;legacy[24]["r"]=30
        let keys=try JSONDecoder().decode([KeyPosition].self,from:JSONSerialization.data(withJSONObject:legacy))
        XCTAssertEqual(KeyboardBlueprint.geometry(for:keys)[24].r,28.56856,accuracy:0.00001)
        XCTAssertEqual(KeyboardHousing.bounds(for:keys),KeyboardHousing.bounds(for:KeyboardBlueprint.geometry(for:keys)))
        legacy[24]["row"]=99
        let unknown=try JSONDecoder().decode([KeyPosition].self,from:JSONSerialization.data(withJSONObject:legacy))
        XCTAssertNil(KeyboardBlueprint.profile(for:unknown))
        XCTAssertEqual(KeyboardBlueprint.geometry(for:unknown)[24].r,30)
    }
    @MainActor func testLegendsKeepBothModifierSidesAndCompoundShortcuts() {
        let action=KeyAction(code:"RGUI(LCTL(RALT(KC_RSFT)))",layer:nil,description:nil,modifiers:["leftShift":true])
        XCTAssertEqual(action.modifierGlyphs.map(\.side),["R","L","R","L"])
        XCTAssertEqual(action.chord.1,"KC_RSFT")
        XCTAssertEqual(action.accessibleLabel,"Right Command + Left Control + Right Option + Left Shift + Right Shift")
        XCTAssertEqual(KeyModifier("KC_RIGHT_CTRL")?.side,"R")
        XCTAssertEqual(KeyModifier("KC_LEFT_SHIFT")?.symbol,"shift")
        for code in ["KC_A","KC_C","KC_G","KC_S"] {XCTAssertNil(KeyModifier(code))}
    }
    @MainActor func testSixActionsAndLongChordsReceiveLargerKeys() throws {
        let ordinary=try JSONDecoder().decode(KeySpec.self,from:Data(#"{"tap":{"code":"KC_A"}}"#.utf8))
        var binding=EditableBinding()
        for stage in ActionStage.allCases {binding[keyPath:stage.path]="RGUI(LSFT(KC_A))"}
        let value=try JSONSerialization.jsonObject(with:JSONEncoder().encode(binding))
        let multi=try JSONDecoder().decode(KeySpec.self,from:JSONSerialization.data(withJSONObject:["keyguru":value]))
        XCTAssertEqual(multi.actions.count,6)
        XCTAssertEqual(KeyboardCanvas.minimumUnit(for:[ordinary]),64)
        XCTAssertEqual(KeyboardCanvas.minimumUnit(for:[ordinary,multi]),144)
        var fourBinding=binding;fourBinding.tripleTap="";fourBinding.tripleHold=""
        let fourValue=try JSONSerialization.jsonObject(with:JSONEncoder().encode(fourBinding))
        let four=try JSONDecoder().decode(KeySpec.self,from:JSONSerialization.data(withJSONObject:["keyguru":fourValue]))
        XCTAssertEqual(KeyboardCanvas.minimumUnit(for:[four]),112)
        let inherited=try JSONDecoder().decode(KeyboardLayout.self,from:JSONSerialization.data(withJSONObject:["title":"Inherited actions","identity":"local/test","layers":[["position":0,"keys":[["keyguru":value]]],["position":1,"keys":[["tap":["code":"KC_TRANSPARENT"]]]]]]))
        XCTAssertEqual(KeyboardCanvas.minimumUnit(for:inherited,layer:1),144)
        let allModifiers=Dictionary(uniqueKeysWithValues:["leftCtrl","rightCtrl","leftAlt","rightAlt","leftShift","rightShift","leftGui","rightGui"].map{($0,true)})
        let compound=try JSONDecoder().decode(KeySpec.self,from:JSONSerialization.data(withJSONObject:["tap":["code":"KC_A","modifiers":allModifiers]]))
        XCTAssertEqual(KeyboardCanvas.minimumUnit(for:[compound]),152)
    }
}
