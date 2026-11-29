import Foundation
import XCTest
@testable import KeyGuru

final class LightingEffectsTests:XCTestCase {
    func testEveryCatalogEffectHasAVisibleBoundedPreview() throws {
        let url=try XCTUnwrap(Bundle.module.url(forResource:"voyager",withExtension:"json",subdirectory:"Fixtures"))
        let draft=try XCTUnwrap(JSONDecoder().decode(ServiceReply.self,from:Data(contentsOf:url)).draft)
        let options=try XCTUnwrap(draft.settings?.first{$0.kind=="effects"}?.options)
        XCTAssertEqual(options.count,48)
        let hits=[LightingHit(index:0,point:CGPoint(x:0.2,y:0.3),time:0),LightingHit(index:4,point:CGPoint(x:0.8,y:0.7),time:0.2)]
        for option in options {
            var visible=false
            for time in [0.2,0.8,1.7,3.0] {
                let effect=LightingEffect(id:option.id,time:time,hue:0.08,saturation:0.8,hits:hits)
                for index in 0..<20 {
                    let point=CGPoint(x:Double(index%5)/4,y:Double(index/5)/3)
                    let sample=effect.sample(at:point,index:index,modifier:index%2==0)
                    for value in [sample.hue,sample.saturation,sample.brightness] {
                        XCTAssertTrue(value.isFinite && (0...1).contains(value),"\(option.id): \(value)")
                    }
                    visible = visible || sample.brightness>0.1
                }
            }
            XCTAssertTrue(visible,"Missing preview: \(option.id)")
        }
    }
    func testReactivePressLightsTheHitAndThenFades() {
        let point=CGPoint(x:0.2,y:0.3)
        let hits=[LightingHit(index:2,point:point,time:1)]
        let lit=LightingEffect(id:"reactiveSimple",time:1,hue:0.1,saturation:1,hits:hits)
        let faded=LightingEffect(id:"reactiveSimple",time:3.1,hue:0.1,saturation:1,hits:hits)
        XCTAssertGreaterThan(lit.sample(at:point,index:2).brightness,0.95)
        XCTAssertLessThan(lit.sample(at:point,index:3).brightness,0.05)
        XCTAssertLessThan(faded.sample(at:point,index:2).brightness,0.05)
    }
    func testStaticEffectsStayStillWhileBreathingChangesAndModifierKeysDiffer() {
        for id in ["alphaMods","gradientUpDown","gradientLeftRight"] {
            XCTAssertFalse(LightingEffect.animated(id))
            let a=LightingEffect(id:id,time:0,hue:0.1,saturation:1).sample(at:.zero,index:0)
            let b=LightingEffect(id:id,time:3,hue:0.1,saturation:1).sample(at:.zero,index:0)
            XCTAssertEqual(a.hue,b.hue);XCTAssertEqual(a.brightness,b.brightness)
        }
        let alpha=LightingEffect(id:"alphaMods",time:0,hue:0.1,saturation:1)
        XCTAssertNotEqual(alpha.sample(at:.zero,index:0).hue,alpha.sample(at:.zero,index:0,modifier:true).hue)
        XCTAssertNotEqual(LightingEffect(id:"breathing",time:0,hue:0.1,saturation:1).sample(at:.zero,index:0).brightness,LightingEffect(id:"breathing",time:1,hue:0.1,saturation:1).sample(at:.zero,index:0).brightness)
    }
}
