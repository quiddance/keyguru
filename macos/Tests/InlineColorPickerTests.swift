import Foundation
import SwiftUI
import XCTest
@testable import KeyGuru

final class InlineColorPickerTests:XCTestCase {
    @MainActor func testHexInputAcceptsShortAndFullRGBAndRejectsInvalidValues() throws {
        for (input,expected) in [("#fa6","#FFAA66"),("36b9b0","#36B9B0"),(" #FFF \n","#FFFFFF"),("000","#000000")] {
            XCTAssertEqual(Theme.hex(try XCTUnwrap(PickerColor.parse(input))),expected)
        }
        for input in ["","#","12","1234","#11223344","##FFF","GGGGGG","#12 456","ＦＦＦ"] {
            XCTAssertNil(PickerColor.parse(input),input)
        }
    }
    @MainActor func testDesaturatedAndBlackColorsRetainTheChosenHue() {
        var value=PickerColor(hue:0.7,saturation:0.8,brightness:0.9)
        value.synchronize(.black)
        XCTAssertEqual(value.hue,0.7);XCTAssertEqual(value.saturation,0.8);XCTAssertEqual(value.brightness,0)
        value.synchronize(.white)
        XCTAssertEqual(value.hue,0.7);XCTAssertEqual(value.saturation,0);XCTAssertEqual(value.brightness,1)
        value.set(position:CGPoint(x:100,y:0),size:CGSize(width:100,height:100))
        XCTAssertNotEqual(Theme.hex(value.color),"#FFFFFF")
        XCTAssertEqual(value.hue,0.7)
    }
    @MainActor func testDraggingClampsBothAxesAndSupportsRGBRoundTrips() {
        var value=PickerColor()
        value.set(position:CGPoint(x:-40,y:200),size:CGSize(width:100,height:100))
        XCTAssertEqual(value.saturation,0);XCTAssertEqual(value.brightness,0)
        value.set(position:CGPoint(x:200,y:-50),size:CGSize(width:100,height:100))
        XCTAssertEqual(value.saturation,1);XCTAssertEqual(value.brightness,1)
        for hex in ["#FFAE64","#36B9B0","#9473F5","#808080","#000000","#FFFFFF"] {
            value.synchronize(Theme.color(hex))
            XCTAssertEqual(Theme.hex(value.color),hex)
        }
    }
}
