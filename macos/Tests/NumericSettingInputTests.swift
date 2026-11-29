import XCTest
@testable import KeyGuru

final class NumericSettingInputTests:XCTestCase {
    func testOnlyChangedValidIntegersAreCommittedAndDuplicateCallbacksAreIgnored() {
        var edit=NumericSettingEdit()
        edit.replace(200)
        XCTAssertNil(edit.takeChange(from:200,in:50...5000))
        for text in ["","two hundred","200.5","49","5001"] {
            edit.text=text
            XCTAssertNil(edit.takeChange(from:200,in:50...5000))
        }
        edit.text="237"
        XCTAssertEqual(edit.takeChange(from:200,in:50...5000),237)
        XCTAssertNil(edit.takeChange(from:200,in:50...5000))
        edit.text="237x"
        edit.text="237"
        XCTAssertEqual(edit.takeChange(from:200,in:50...5000),237)
        edit.replace(200)
        edit.text="237"
        XCTAssertEqual(edit.takeChange(from:200,in:50...5000),237)
    }
    func testZeroTimeoutsSignedRotationAndRangeBoundariesRemainExact() {
        var edit=NumericSettingEdit()
        for (range,value) in [(0...8000,0),(-180...180,-180),(-180...180,180),(50...5000,5000)] {
            edit.replace(value)
            XCTAssertEqual(edit.number(in:range),value)
        }
        edit.text="-181"
        XCTAssertNil(edit.number(in: -180...180))
    }
}
