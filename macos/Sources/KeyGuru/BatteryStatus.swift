import SwiftUI

struct BatteryStatus:View {
    let batteries:KeyboardBatteries
    var body:some View {
        HStack(spacing:24) {
            battery("Left",value:batteries.left)
            battery("Right",value:batteries.right)
        }.font(.callout)
    }
    private func battery(_ title:String,value:KeyboardBattery)->some View {
        let level=value.level
        let symbol=value.charging==true ? "battery.100percent.bolt":level.map{"battery.\(min(100,max(0,($0+12)/25*25)))percent"} ?? "questionmark.circle"
        return Label("\(title) · \(level.map{"\($0)%"} ?? "Unknown")\(value.charging==true ? " · Charging":"")",systemImage:symbol)
            .foregroundStyle(level != nil && level!<15 ? Color.orange:Color.secondary)
            .accessibilityLabel("\(title) battery, \(level.map{"\($0) percent"} ?? "level unknown")\(value.charging==true ? ", charging":"")")
    }
}
