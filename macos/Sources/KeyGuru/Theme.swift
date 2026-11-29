import AppKit
import SwiftUI

enum Theme {
    static let action = adaptive(light:0xbf4009,dark:0xffae64)
    static let actionFill = Color(red:0.75,green:0.25,blue:0.035)
    static let apricot = Color(red:1,green:0.68,blue:0.39)
    static let ink = Color(red:0.035,green:0.19,blue:0.21)
    static let canvas = adaptive(light:0xf8f7f2,dark:0x10292c)
    static let sidebar = adaptive(light:0xe4eeea,dark:0x092024)
    static let plate = adaptive(light:0xdce7e0,dark:0x15383b)
    static let keyFace = adaptive(light:0xfffaed,dark:0x285054)
    static let keyShade = adaptive(light:0xf2e9d6,dark:0x244448)
    static let keySide = adaptive(light:0xc5bca8,dark:0x071b1e)
    static func color(_ hex:String) -> Color {
        let value=UInt32(hex.trimmingCharacters(in:CharacterSet(charactersIn:"#")),radix:16) ?? 0
        return Color(red:Double((value>>16)&255)/255,green:Double((value>>8)&255)/255,blue:Double(value&255)/255)
    }
    static func hex(_ color:Color) -> String {
        guard let rgb=NSColor(color).usingColorSpace(.sRGB) else{return "#000000"}
        return String(format:"#%02X%02X%02X",Int((min(1,max(0,rgb.redComponent))*255).rounded()),Int((min(1,max(0,rgb.greenComponent))*255).rounded()),Int((min(1,max(0,rgb.blueComponent))*255).rounded()))
    }

    static func keyLighting(_ hex:String,inherited:Bool)->(face:Color,ink:Color) {
        let value=UInt32(hex.trimmingCharacters(in:CharacterSet(charactersIn:"#")),radix:16) ?? 0
        var channels=[Double((value>>16)&255)/255,Double((value>>8)&255)/255,Double(value&255)/255]
        if inherited {
            let gray=channels[0]*0.2126+channels[1]*0.7152+channels[2]*0.0722
            channels=channels.map{$0*0.55+gray*0.45}
        }
        let linear=channels.map{$0<=0.04045 ? $0/12.92:pow(($0+0.055)/1.055,2.4)}
        let luminance=linear[0]*0.2126+linear[1]*0.7152+linear[2]*0.0722
        return (Color(red:channels[0],green:channels[1],blue:channels[2]),luminance>0.179 ? .black:.white)
    }

    private static func adaptive(light:UInt32,dark:UInt32)->Color {
        Color(nsColor:NSColor(name:nil) { appearance in
            let value = appearance.bestMatch(from:[.darkAqua,.aqua]) == .darkAqua ? dark : light
            return NSColor(srgbRed:Double((value>>16)&255)/255,green:Double((value>>8)&255)/255,blue:Double(value&255)/255,alpha:1)
        })
    }
}

struct BrandMark: View {
    let size:CGFloat
    var body:some View {
        if let path=Bundle.main.path(forResource:"AppIcon",ofType:"png"),let image=NSImage(contentsOfFile:path) {
            Image(nsImage:image).resizable().interpolation(.high).scaledToFit().frame(width:size,height:size).accessibilityHidden(true)
        } else {Image(systemName:"keyboard.fill").font(.system(size:size*0.55)).frame(width:size,height:size).foregroundStyle(Theme.action).accessibilityHidden(true)}
    }
}
