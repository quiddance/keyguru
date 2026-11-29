import Foundation
import XCTest
@testable import KeyGuru

final class StudioTooltipTests:XCTestCase {
    @MainActor func testTooltipStaysInsideTheViewportAtEachEdge() {
        let size=CGSize(width:480,height:300)
        for anchor in [CGRect(x:0,y:0,width:32,height:32),CGRect(x:448,y:0,width:32,height:32),CGRect(x:0,y:268,width:32,height:32),CGRect(x:448,y:268,width:32,height:32)] {
            let frame=StudioTooltipGeometry.frame(for:anchor,in:size)
            XCTAssertGreaterThanOrEqual(frame.minX,8);XCTAssertLessThanOrEqual(frame.maxX,size.width-8)
            XCTAssertGreaterThanOrEqual(frame.minY,8);XCTAssertLessThanOrEqual(frame.maxY,size.height-8)
            XCTAssertFalse(frame.intersects(anchor))
        }
    }
    @MainActor func testTooltipPrefersBelowAndFitsANarrowViewport() {
        let anchor=CGRect(x:100,y:40,width:32,height:32)
        let frame=StudioTooltipGeometry.frame(for:anchor,in:CGSize(width:200,height:180))
        XCTAssertEqual(frame.minY,anchor.maxY+8)
        XCTAssertEqual(frame.width,184)
        XCTAssertEqual(frame.minX,8)
    }
}
