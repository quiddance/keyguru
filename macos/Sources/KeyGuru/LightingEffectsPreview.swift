import AppKit
import SwiftUI

struct LightingEffectsPreview:View {
    private var geometry:[KeyPosition] {KeyboardBlueprint.geometry(for:keyboard.geometry,model:keyboard.keyboardModel)}
    let keyboard:KeyboardState
    let options:[SettingEffect]
    let disabled:Set<String>
    @Binding var selection:String
    @State private var color=Theme.apricot
    @State private var speed=1.0
    @State private var playing=true
    @State private var started=Date()
    @State private var elapsed=0.0
    @State private var hits:[LightingHit]=[]
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase
    private var animated:Bool {LightingEffect.animated(selection)}
    private var running:Bool {playing && animated && !reduceMotion && scenePhase == .active}
    private func time(_ date:Date)->Double {reduceMotion ? 1:elapsed+(playing ? date.timeIntervalSince(started):0)}

    var body:some View {
        VStack(alignment:.leading,spacing:12) {
            HStack(spacing:12) {
                Picker("Preview",selection:$selection){ForEach(options){Text($0.title).tag($0.id)}}
                Button {
                    if playing {elapsed=time(Date())}else{started=Date()}
                    playing.toggle()
                } label:{Image(systemName:playing ? "pause.fill":"play.fill")}
                    .disabled(!animated || reduceMotion).accessibilityLabel(playing ? "Pause lighting preview":"Play lighting preview")
            }
            let rgb=NSColor(color).usingColorSpace(.sRGB) ?? .orange
            TimelineView(.animation(minimumInterval:1.0/24,paused:!running)) {timeline in
                let seconds=time(timeline.date)*speed
                LightingPreviewKeyboard(keyboard:keyboard,effect:LightingEffect(id:selection,time:seconds,hue:Double(rgb.hueComponent),saturation:Double(rgb.saturationComponent),hits:demoHits(at:seconds)+hits.filter{seconds-$0.time<4})) {index,point in
                    hits=Array((hits+[LightingHit(index:index,point:point,time:seconds)]).suffix(8))
                }.frame(minHeight:130,idealHeight:190,maxHeight:220)
            }.background(Theme.plate,in:RoundedRectangle(cornerRadius:12))
            InlineColorPicker("Preview color",selection:$color).frame(maxWidth:380,alignment:.leading)
            speedControl
            if LightingEffect.reactive(selection) {
                HStack {
                    Text("Sample typing · click a key to try it.").font(.caption).foregroundStyle(.secondary)
                    Spacer(minLength:8)
                    Button("Simulate Press") {
                        guard let key=geometry.first else{return}
                        let bounds=KeyboardView.bounds(for:geometry),center=KeyboardView.center(key)
                        hits=Array((hits+[LightingHit(index:0,point:CGPoint(x:(center.x-bounds.minX)/max(bounds.width,1),y:(center.y-bounds.minY)/max(bounds.height,1)),time:time(Date())*speed)]).suffix(8))
                    }
                }
            }
            HStack(spacing:8) {
                Label(disabled.contains(selection) ? "Not included in firmware":"Included in firmware",systemImage:disabled.contains(selection) ? "minus.circle":"checkmark.circle")
                if reduceMotion {Text("· Motion reduced")}
            }.font(.caption).foregroundStyle(.secondary)
            Text("Approximate preview. Colors and timing can differ on the keyboard. Preview controls don’t change your firmware.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
        }
        .onChange(of:selection){_,_ in elapsed=0;started=Date();hits=[]}
        .onChange(of:speed){_,_ in hits=[]}
    }
    private var speedControl:some View {
        HStack(spacing:8){Text("Speed").foregroundStyle(.secondary);Slider(value:$speed,in:0.25...2){Text("Preview speed")}.labelsHidden().frame(minWidth:70,maxWidth:150).accessibilityValue(String(format:"%.1f times",speed))}.disabled(!animated)
    }
    private func demoHits(at time:Double)->[LightingHit] {
        guard !geometry.isEmpty else{return []}
        let bounds=KeyboardView.bounds(for:geometry)
        let tick=Int(floor(time/0.7))
        return (0..<4).compactMap {offset in
            guard tick>=offset else{return nil}
            let step=tick-offset,index=(step*17+11)%geometry.count
            let center=KeyboardView.center(geometry[index])
            return LightingHit(index:index,point:CGPoint(x:(center.x-bounds.minX)/max(bounds.width,1),y:(center.y-bounds.minY)/max(bounds.height,1)),time:Double(step)*0.7)
        }
    }
}

private struct LightingPreviewKeyboard:View {
    private var geometry:[KeyPosition] {KeyboardBlueprint.geometry(for:keyboard.geometry,model:keyboard.keyboardModel)}
    let keyboard:KeyboardState
    let effect:LightingEffect
    let press:(Int,CGPoint)->Void
    var body:some View {
        GeometryReader {proxy in
            let box=KeyboardView.bounds(for:geometry)
            let scale=max(0.01,min((proxy.size.width-24)/max(box.width,1),(proxy.size.height-24)/max(box.height,1)))
            let origin=CGPoint(x:(proxy.size.width-box.width*scale)/2,y:(proxy.size.height-box.height*scale)/2)
            let blueprint=KeyboardBlueprint.profile(for:geometry,model:keyboard.keyboardModel)
            let gutter:CGFloat=blueprint == nil ? 3:0
            Canvas {context,_ in
                for (index,key) in geometry.enumerated() {
                    let center=KeyboardView.center(key)
                    let point=CGPoint(x:(center.x-box.minX)/max(box.width,1),y:(center.y-box.minY)/max(box.height,1))
                    let spec=keyboard.layout?.displayKey(layer:0,index:index).key
                    let modifier=spec?.actions.contains{!($0.action.chord.0.isEmpty) || ["command","control","shift","option"].contains($0.action.symbol ?? "") || $0.action.targetLayer != nil} ?? false
                    let sample=effect.sample(at:point,index:index,modifier:modifier)
                    let fill=Color(hue:sample.hue,saturation:sample.saturation,brightness:sample.brightness)
                    var keyContext=context
                    keyContext.translateBy(x:origin.x+(center.x-box.minX)*scale,y:origin.y+(center.y-box.minY)*scale)
                    keyContext.rotate(by:.degrees(key.r))
                    let rect=CGRect(x:-(key.w*scale-gutter)/2,y:-(key.h*scale-gutter)/2,width:max(1,key.w*scale-gutter),height:max(1,key.h*scale-gutter))
                    let path=KeycapOutline(blueprint:blueprint?.keyPathsLocal[safe:index]?.path,cornerRadius:3).path(in:rect)
                    var glow=keyContext
                    glow.addFilter(.shadow(color:fill.opacity(0.55),radius:4,x:0,y:2))
                    glow.fill(path,with:.color(fill))
                    keyContext.stroke(path,with:.color(.white.opacity(0.18)),lineWidth:0.5)
                }
            }.contentShape(Rectangle()).onTapGesture {location in
                let position=CGPoint(x:(location.x-origin.x)/scale+box.minX,y:(location.y-origin.y)/scale+box.minY)
                for (index,key) in geometry.enumerated() {
                    let center=KeyboardView.center(key),angle=key.r * .pi/180
                    let dx=position.x-center.x,dy=position.y-center.y
                    let local=CGPoint(x:dx*cos(angle)+dy*sin(angle),y:-dx*sin(angle)+dy*cos(angle))
                    let rect=CGRect(x:-key.w/2,y:-key.h/2,width:key.w,height:key.h)
                    let path=blueprint?.keyPathsLocal[safe:index]?.path
                    if path != nil ? KeycapOutline(blueprint:path).path(in:rect).contains(local):rect.contains(local) {
                        press(index,CGPoint(x:(center.x-box.minX)/max(box.width,1),y:(center.y-box.minY)/max(box.height,1)));break
                    }
                }
            }.accessibilityElement(children:.ignore).accessibilityLabel("Keyboard lighting preview. Use Simulate Press to test reactive effects.")
        }
    }
}

struct LightingHit {let index:Int,point:CGPoint,time:Double}
struct LightingSample {let hue:Double,saturation:Double,brightness:Double}

// shortcut: illustrative patterns use layout coordinates, not firmware LED wiring; use a firmware simulator for exact matching.
struct LightingEffect {
    let id:String,time:Double,hue:Double,saturation:Double
    var hits:[LightingHit]=[]
    static func animated(_ id:String)->Bool {!(["alphaMods","gradientUpDown","gradientLeftRight"].contains(id))}
    static func reactive(_ id:String)->Bool {id.hasPrefix("reactive") || id=="typingHeatmap"}
    private func fraction(_ value:Double)->Double {value-floor(value)}
    private func noise(_ value:Double)->Double {fraction(sin(value*12.9898+78.233)*43758.5453)}
    func sample(at point:CGPoint,index:Int,modifier:Bool=false)->LightingSample {
        let x=Double(point.x),y=Double(point.y),t=time*0.25
        let dx=x-0.5,dy=(y-0.5)*0.55,r=hypot(dx,dy),angle=atan2(dy,dx)/(2 * .pi)
        let wave=(sin(2 * .pi*(x-t))+1)/2
        var h=hue,s=saturation,v=1.0
        switch id {
        case "alphaMods":h += modifier ? 0.38:0
        case "gradientUpDown":h += y*0.5
        case "gradientLeftRight":h += x*0.5
        case "breathing":v=0.04+0.96*pow((sin(time*1.7)+1)/2,2)
        case "bandSat":s *= wave
        case "bandHue":v=0.03+0.97*pow(wave,4)
        case "spinBandSat","spinBandHue","spiralSat","spiralVal":
            let band=(sin(2 * .pi*(angle*3-t+(id.hasPrefix("spiral") ? r*3:0)))+1)/2
            if id.hasSuffix("Sat"){s *= band}else{v=0.03+0.97*pow(band,3)}
        case "cycleAll":h += t
        case "cycleLeftRight":h += x-t
        case "cycleUpDown":h += y-t
        case "rainbowChevron":h += x+abs(dy)*2-t
        case "cycleOutIn":h += r*2+t
        case "cycleOutInDual":h += abs(fraction(x*2)-0.5)*2+t
        case "cyclePinwheel":h += angle-t
        case "cycleSpiral":h += angle+r*3-t
        case "dualBeacon","rainbowBeacon":h += (dx*cos(time)+dy*sin(time))*(id=="dualBeacon" ? 2:5)
        case "rainbowPinwheels":h += atan2(dy,x-(x<0.5 ? 0.25:0.75))/(2 * .pi)-t
        case "flowerBlooming":h += (x<0.5 ? x:-x)*4+t+y
        case "raindrops","jellybeansRaindrops":
            let seed=Double(index)*3+floor(time*0.5+noise(Double(index))*5)
            h=noise(seed);if id=="jellybeansRaindrops"{s=noise(seed+9)}
        case "hueBreathing":h += sin(time)*0.12
        case "pendulum":h += sin(time+dx*3)*0.12
        case "wave":h += sin(time-x*6)*0.12
        case "pixelFractal":v=noise(floor(abs(dx)*24)+floor(t*4))>0.5 ? 1:0.03
        case "pixelFlow":h=noise(floor(Double(index)*0.2-t*8));v=0.05+0.95*pow((sin(Double(index)*0.5-time*2)+1)/2,3)
        case "pixelRain":let seed=Double(index)+floor(time*3)*53;h=noise(seed);v=noise(seed+29)>0.78 ? 1:0.03
        case "digitalRain":h=0.34;s=1;v=max(0.03,1-fraction(y-t+noise(floor(x*18)))*4)
        case "typingHeatmap":
            let energy=hits.reduce(0.0){$0+max(0,1-(time-$1.time)/3)*exp(-hypot(x-$1.point.x,y-$1.point.y)*8)}
            h=0.62*(1-min(1,energy));v=0.08+0.92*min(1,energy)
        case "reactiveSimple","reactive","reactiveWide","reactiveMultiwide","reactiveCross","reactiveMulticross","reactiveNexus","reactiveMultinexus","reactiveSplash","reactiveMultisplash","reactiveSolidSplash","reactiveSolidMultisplash":
            var energy=0.0
            let active=id.lowercased().contains("multi") ? hits:Array(hits.suffix(1))
            for hit in active {
                let age=time-hit.time
                guard age>=0 && age<2 else{continue}
                let hx=abs(x-hit.point.x),hy=abs(y-hit.point.y),distance=hypot(hx,hy)
                let fade=max(0,1-age/2),cross=max(exp(-hx*40),exp(-hy*40))
                var pulse=hit.index==index ? fade:0
                if id.lowercased().contains("wide"){pulse=exp(-distance*8)*fade}
                if id.lowercased().contains("cross"){pulse=cross*fade}
                if id.lowercased().contains("nexus"){pulse=cross*exp(-pow((distance-age*0.4)*12,2))*fade}
                if id.lowercased().contains("splash"){pulse=exp(-pow((distance-age*0.4)*14,2))*fade}
                energy=min(1,energy+pulse)
            }
            v=id=="reactive" ? 0.6:0.02+energy*0.98
            if id=="reactive"{h += energy*0.3}
            else if id.contains("Splash") || id.contains("Multisplash"){h += r*2-t}
            if id.contains("Solid"){h=hue}
        case "starlight","starlightDualHue","starlightDualSat":
            let seed=noise(Double(index)),pulse=pow(max(0,sin(time*1.7+seed*2 * .pi)),5)
            v=0.02+0.98*pulse
            if id=="starlightDualHue"{h += (seed-0.5)*0.24}
            if id=="starlightDualSat"{s *= 0.5+seed*0.5}
        case "riverflow":v=0.04+0.96*pow((sin(time*1.7-x*5-y*2)+1)/2,2)
        default:v=0
        }
        return LightingSample(hue:fraction(h),saturation:min(1,max(0,s)),brightness:min(1,max(0,v)))
    }
}
