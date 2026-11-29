import Foundation
import AppKit
import XCTest
import SwiftUI
@testable import KeyGuru

final class ContractTests: XCTestCase {
    func testWirelessStateKeepsUnknownBatteryValuesAndOldConfigDefaults() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        var reply=try XCTUnwrap(JSONSerialization.jsonObject(with:Data(contentsOf:url)) as? [String:Any])
        var state=reply["state"] as! [String:Any],keyboard=state["connected"] as! [String:Any]
        keyboard["model"]="wireless_voyager";keyboard["pid"]=0x1978;keyboard["transport"]="bluetooth";keyboard["bluetooth_id"]="peripheral-uuid";state["connected"]=keyboard
        state["batteries"]=["left":["level":0,"charging":false,"usb":false],"right":["level":NSNull(),"charging":NSNull(),"usb":NSNull()]]
        state["protocol"]=6;state["connecting"]=true;reply["state"]=state
        let decoded=try JSONDecoder().decode(ServiceReply.self,from:JSONSerialization.data(withJSONObject:reply))
        XCTAssertEqual(decoded.state?.keyboardModel,"wireless_voyager");XCTAssertEqual(decoded.state?.connected?.connectionName,"Bluetooth")
        XCTAssertEqual(decoded.state?.batteries?.left.level,0);XCTAssertEqual(decoded.state?.batteries?.left.charging,false)
        XCTAssertNil(decoded.state?.batteries?.right.level);XCTAssertNil(decoded.state?.batteries?.right.charging)
        XCTAssertFalse(try XCTUnwrap(decoded.state?.config.bluetoothEnabled))
        XCTAssertEqual(KeyboardTarget.all.first{$0.pid==0x1978}?.model,"wireless_voyager")
        XCTAssertEqual(KeyAction(code:"BT_MENU",layer:nil,description:nil).label,"Bluetooth")
        XCTAssertEqual(KeyAction(code:"ZSA_SHP",layer:nil,description:nil).symbol,"power")
    }
    @MainActor func testLitKeysKeepReadableLegendsIncludingMutedInheritedKeys() throws {
        for hex in ["#FFFFFF","#000000","#FF0000","#00FF00","#0000FF","#FFAE64","#841DCC"] {
            for inherited in [false,true] {
                let lighting=Theme.keyLighting(hex,inherited:inherited)
                func luminance(_ color:Color) throws -> Double {
                    let rgb=try XCTUnwrap(NSColor(color).usingColorSpace(.sRGB))
                    let components:[Double]=[Double(rgb.redComponent),Double(rgb.greenComponent),Double(rgb.blueComponent)]
                    let channels:[Double]=components.map{$0<=0.04045 ? $0/12.92:pow(($0+0.055)/1.055,2.4)}
                    return channels[0]*0.2126+channels[1]*0.7152+channels[2]*0.0722
                }
                let face=try luminance(lighting.face),ink=try luminance(lighting.ink)
                XCTAssertGreaterThanOrEqual((max(face,ink)+0.05)/(min(face,ink)+0.05),4.5,"\(hex), inherited: \(inherited)")
            }
        }
    }
    func testSettingSearchFindsDescriptionsAndLightingEffects() throws {
        let data=Data(#"{"key":"disabledAnimations","title":"Lighting effects","group":"Lighting","unit":"","kind":"effects","default":[],"min":0,"max":48,"description":"Choose firmware animations","options":[{"id":"breathing","title":"Breathing"}]}"#.utf8)
        let setting=try JSONDecoder().decode(KeyboardSetting.self,from:data)
        XCTAssertTrue(setting.matches("breathing"))
        XCTAssertTrue(setting.matches("firmware"))
        XCTAssertTrue(setting.matches("lighting"))
        XCTAssertFalse(setting.matches("mouse"))
        XCTAssertEqual(setting.options?.first?.id,"breathing")
    }
    @MainActor func testLayerDragLayoutCollapsesAndReservesExactDraggedSize() {
        let widths: [CGFloat] = [80, 125, 60, 95]
        let normal = LayerStripView.frames(widths: widths, dragged: nil, insertion: nil)
        let collapsed = LayerStripView.frames(widths: widths, dragged: 1, insertion: nil)
        XCTAssertNil(collapsed.buttons[1]); XCTAssertNil(collapsed.placeholder)
        XCTAssertEqual(collapsed.buttons[2]?.minX, 86)
        XCTAssertEqual(normal.buttons[2]?.minX, 217)
        for slot in 0...3 {
            let layout = LayerStripView.frames(widths: widths, dragged: 1, insertion: slot)
            XCTAssertEqual(layout.placeholder?.size, normal.buttons[1]?.size)
            XCTAssertEqual(layout.width, normal.width)
            XCTAssertEqual(layout.buttons.count, 3)
        }
        let restored = LayerStripView.frames(widths: widths, dragged: nil, insertion: nil)
        XCTAssertEqual(restored.buttons, normal.buttons)
    }
    @MainActor func testLayerSelectionFollowsMovedLayerInEitherDirection() {
        XCTAssertEqual((0..<4).map{LayoutEditorView.movedSelection($0,from:1,to:3)},[0,3,1,2])
        XCTAssertEqual((0..<4).map{LayoutEditorView.movedSelection($0,from:3,to:0)},[1,2,3,0])
        XCTAssertEqual(LayoutEditorView.movedSelection(2,from:1,to:1),2)
    }
    func testRustSnapshotAndOryxLayoutContract() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        let reply=try JSONDecoder().decode(ServiceReply.self,from:Data(contentsOf:url))
        let state=try XCTUnwrap(reply.state)
        XCTAssertTrue(reply.ok)
        XCTAssertTrue(state.layerKnown)
        XCTAssertEqual(state.geometry.count,52)
        XCTAssertEqual(state.layout?.layers.first?.keys.count,52)
        XCTAssertEqual(state.layout?.layers.first?.keys.first?.tap?.label,"=")
        XCTAssertEqual(state.layout?.layers.first?.keys[26].tap?.label,"6")
        XCTAssertEqual(state.geometry[26].row,6)
        XCTAssertEqual(state.geometry[26].col,0)
        XCTAssertEqual(state.config.smartLayers.first?.bundleID,"com.apple.Terminal")
        XCTAssertEqual(reply.draft?.geometry.count,52)
        XCTAssertEqual(reply.draft?.bindings.first?.first?.binding?.hold,"KC_ESCAPE")
        XCTAssertEqual(reply.workbench?.localBuilds,true)
        XCTAssertNil(reply.workbench?.oryxSync)
        var current=try XCTUnwrap(JSONSerialization.jsonObject(with:Data(contentsOf:url)) as? [String:Any])
        var workbench=try XCTUnwrap(current["workbench"] as? [String:Any])
        workbench["oryx_sync"]=true;current["workbench"]=workbench
        XCTAssertEqual(try JSONDecoder().decode(ServiceReply.self,from:JSONSerialization.data(withJSONObject:current)).workbench?.oryxSync,true)
        let encoded=try XCTUnwrap(JSONSerialization.jsonObject(with:JSONEncoder().encode(state.config)) as? [String:Any])
        XCTAssertEqual(encoded["api_enabled"] as? Bool,true)
        XCTAssertNil(encoded["apiEnabled"])
        XCTAssertGreaterThan(reply.draft?.catalog?.count ?? 0,5000)
        XCTAssertEqual(reply.draft?.document.layout.navigators?["right"]?.object["kind"]?.string,"trackball")
    }
    func testOldBindingsGainOptionalStagesAndKeepTheWireNames() throws {
        let binding=try JSONDecoder().decode(EditableBinding.self,from:Data(#"{"tap":"KC_A","hold":"KC_LEFT_CTRL","double_tap":"","tap_hold":""}"#.utf8))
        XCTAssertEqual(binding.tripleTap,"");XCTAssertTrue(binding.macros.isEmpty)
        var edited=binding;edited.tripleTap="KC_C";edited.tappingTerm=280
        let encoded=try XCTUnwrap(JSONSerialization.jsonObject(with:JSONEncoder().encode(edited)) as? [String:Any])
        XCTAssertEqual(encoded["triple_tap"] as? String,"KC_C");XCTAssertEqual(encoded["tapping_term"] as? Int,280)
        XCTAssertNil(encoded["tripleTap"])
    }
    func testIconLegendsPreserveShortcutModifiers() {
        let key=KeyAction(code:"LGUI(LSFT(KC_LEFT))",layer:nil,description:nil)
        XCTAssertEqual(key.chord.0,["command","shift"]);XCTAssertEqual(key.symbol,"arrow.left")
        XCTAssertEqual(KeyAction(code:"KC_BACKSPACE",layer:nil,description:nil).symbol,"delete.left")
        XCTAssertEqual(KeyAction(code:"MO(5)",layer:nil,description:nil).targetLayer,5)
        XCTAssertEqual(key.accessibleLabel,"Left Command + Left Shift + Left")
    }
    func testTransparentThumbsShowBaseLegendsAndKeepNoActionBlank() throws {
        let data=Data(#"{"title":"Test","identity":"a/b","layers":[{"position":0,"keys":[{"tap":{"code":"KC_SPACE"},"hold":{"code":"MO","layer":2}}]},{"position":1,"keys":[{"tap":null,"hold":null}]},{"position":2,"keys":[{"tap":{"code":"KC_NO"}}]}]}"#.utf8)
        let layout=try JSONDecoder().decode(KeyboardLayout.self,from:data)
        let inherited=layout.displayKey(layer:1,index:0)
        XCTAssertTrue(inherited.inherited);XCTAssertEqual(inherited.key?.primaryAction?.symbol,"space")
        XCTAssertEqual(inherited.key?.secondaryAction?.targetLayer,2)
        XCTAssertFalse(layout.displayKey(layer:2,index:0).inherited)
        XCTAssertEqual(layout.displayKey(layer:2,index:0).key?.primaryAction?.label,"")
    }
    func testEveryStageAndMacroCanSupplyThePrimaryLegend() throws {
        for stage in ActionStage.allCases {
            for macro in [false,true] {
                var binding=EditableBinding()
                if macro {binding.macros[stage.rawValue]=[MacroStep(code:"KC_A")]}
                else {binding[keyPath:stage.path]="KC_A"}
                let value=try JSONSerialization.jsonObject(with:JSONEncoder().encode(binding))
                let key=try JSONDecoder().decode(KeySpec.self,from:JSONSerialization.data(withJSONObject:["keyguru":value]))
                XCTAssertEqual(key.actions.first?.stage,stage)
                XCTAssertEqual(key.primaryAction?.label,macro ? "Macro":"A")
                XCTAssertEqual(key.actionCount,1)
            }
        }
    }
    func testMacroNamesAndVoyagerThumbPresentation() throws {
        let key=try JSONDecoder().decode(KeySpec.self,from:Data(#"{"keyguru":{"macros":{"tap":[{"code":"KC_A","delay":100}]},"macro_labels":{"tap":"Hello 👋"}}}"#.utf8))
        XCTAssertEqual(key.label,"Hello 👋")
        let encoded=try JSONSerialization.jsonObject(with:JSONEncoder().encode(try XCTUnwrap(key.keyguru))) as? [String:Any]
        XCTAssertEqual((encoded?["macro_labels"] as? [String:String])?["tap"],"Hello 👋")
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        let geometry=try XCTUnwrap(JSONDecoder().decode(ServiceReply.self,from:Data(contentsOf:url)).state?.geometry)
        XCTAssertEqual(geometry[24].r,30);XCTAssertEqual(geometry[51].r,-30)
        XCTAssertEqual(geometry[25].h,1.5);XCTAssertEqual(geometry[50].h,1.5)
        XCTAssertEqual(geometry[24].identity,"5:0");XCTAssertEqual(geometry[50].identity,"11:5")
        XCTAssertNil(JSONValue.number(1.5).int);XCTAssertEqual(JSONValue.number(2).int,2)
    }
}
