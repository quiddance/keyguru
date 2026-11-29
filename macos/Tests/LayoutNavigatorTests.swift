import SwiftUI
import XCTest
@testable import KeyGuru

final class LayoutNavigatorTests:XCTestCase {
    @MainActor func testInlineControlsNeverEditADifferentOpenDraft() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        let reply=try JSONDecoder().decode(ServiceReply.self,from:Data(contentsOf:url))
        let draft=try XCTUnwrap(reply.draft)
        XCTAssertNotNil(NavigatorPopover.editableDraft(draft,identity:draft.document.layout.identity))
        XCTAssertNil(NavigatorPopover.editableDraft(draft,identity:"local/different-layout"))
        XCTAssertNil(NavigatorPopover.editableDraft(nil,identity:draft.document.layout.identity))
    }
    @MainActor func testInlineAdjustmentPreservesAdvancedAndUnknownOryxFields() {
        let original:[String:JSONValue]=["kind":.string("trackball"),"sensitivity":.number(40),"rotation":.number(-32),"dragScrollLayers":.array([.number(2)]),"futureSetting":.object(["enabled":.bool(true)])]
        let next=NavigatorPopover.changing(original,key:"sensitivity",value:.number(65))
        XCTAssertEqual(next["sensitivity"],.number(65))
        for key in ["kind","rotation","dragScrollLayers","futureSetting"] {XCTAssertEqual(next[key],original[key])}
        XCTAssertEqual(original["sensitivity"],.number(40))
    }
    @MainActor func testScrollControlUsesDefaultsForOryxNullAndRunsFromSlowToFast() {
        XCTAssertEqual(NavigatorPopover.scrollSpeed(in:[:]),51)
        XCTAssertEqual(NavigatorPopover.scrollSpeed(in:["scrollSensitivity":.null]),51)
        XCTAssertEqual(NavigatorPopover.scrollSpeed(in:["scrollSensitivity":.number(100)]),1)
        XCTAssertEqual(NavigatorPopover.scrollSpeed(in:["scrollSensitivity":.number(1)]),100)
    }
    @MainActor func testChooserExplainsTypesAlreadyAssignedToTheOtherSide() throws {
        let rightBall=try layout(["right":["kind":"trackball"]])
        XCTAssertFalse(LayoutNavigator.canAssign("trackball",side:"left",layout:rightBall))
        XCTAssertTrue(LayoutNavigator.canAssign("trackpad",side:"left",layout:rightBall))
        XCTAssertTrue(LayoutNavigator.canAssign("trackball",side:"right",layout:rightBall))
        let leftPad=try layout(["left":["kind":"trackpad"],"right":NSNull()])
        XCTAssertFalse(LayoutNavigator.canAssign("trackpad",side:"right",layout:leftPad))
        XCTAssertTrue(LayoutNavigator.canAssign("trackball",side:"right",layout:leftPad))
    }
    private func geometries() throws -> [String:[KeyPosition]] {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"geometry",withExtension:"json",subdirectory:"Fixtures"))
        return try JSONDecoder().decode([String:[KeyPosition]].self,from:Data(contentsOf:url))
    }
    private func layout(_ navigators:[String:Any]) throws -> KeyboardLayout {
        try JSONDecoder().decode(KeyboardLayout.self,from:JSONSerialization.data(withJSONObject:["title":"Navigator test","identity":"local/test","layers":[],"navigators":navigators]))
    }
    @MainActor func testDeviceKindsAndEmptyMountsFollowLayoutMetadata() throws {
        let geometry=try XCTUnwrap(geometries()["voyager"])
        let configured=try layout(["left":["kind":"trackpad"],"right":["kind":"trackball"]])
        let devices=LayoutNavigator.placements(layout:configured,geometry:geometry,includeEmpty:true)
        XCTAssertEqual(devices.map(\.side),["left","right"])
        XCTAssertEqual(devices.map(\.title),["Trackpad","Trackball"])
        XCTAssertEqual(devices.last?.accessibilityLabel,"Configure right Navigator trackball")
        let absent=try layout(["left":NSNull(),"right":["kind":"unknown"]])
        XCTAssertTrue(LayoutNavigator.placements(layout:absent,geometry:geometry,includeEmpty:false).isEmpty)
        XCTAssertEqual(LayoutNavigator.placements(layout:absent,geometry:geometry,includeEmpty:true).map(\.title),["Add Navigator","Add Navigator"])
        XCTAssertTrue(LayoutNavigator.placements(layout:nil,geometry:geometry,includeEmpty:true).isEmpty)
        XCTAssertTrue(LayoutNavigator.placements(layout:configured,geometry:try XCTUnwrap(geometries()["planck"]),includeEmpty:true).isEmpty)
    }
    @MainActor func testNavigatorControlsStayBetweenTheHalvesAndClearOfKeys() throws {
        let models=try geometries(),configured=try layout(["left":["kind":"trackpad"],"right":["kind":"trackball"]])
        for name in ["voyager","moonlander","ergodox"] {
            let keys=try XCTUnwrap(models[name])
            let devices=LayoutNavigator.placements(layout:configured,geometry:keys,includeEmpty:false)
            XCTAssertEqual(devices.count,2)
            XCTAssertFalse(devices[0].frame.intersects(devices[1].frame))
            for device in devices {
                XCTAssertTrue(KeyboardHousing.bounds(for:keys).contains(device.frame))
                for key in keys {XCTAssertFalse(device.frame.intersects(KeyboardView.bounds(for:[key])),"\(name) Navigator overlaps \(key.identity)")}
            }
        }
    }
}
