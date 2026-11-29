import SwiftUI

struct BlueprintPath:Decodable {
    let path:Path
    init(from decoder:Decoder) throws {
        var commands=try decoder.unkeyedContainer(),path=Path()
        while !commands.isAtEnd {
            var command=try commands.nestedUnkeyedContainer()
            let operation=try command.decode(String.self)
            func point() throws -> CGPoint {
                let x=try command.decode(Double.self),y=try command.decode(Double.self)
                guard x.isFinite && y.isFinite else {throw DecodingError.dataCorruptedError(in:command,debugDescription:"Non-finite blueprint coordinate")}
                return CGPoint(x:x,y:y)
            }
            switch operation {
            case "m":path.move(to:try point())
            case "l":path.addLine(to:try point())
            case "c":
                let first=try point(),second=try point(),end=try point()
                path.addCurve(to:end,control1:first,control2:second)
            case "z":path.closeSubpath()
            default:throw DecodingError.dataCorruptedError(in:command,debugDescription:"Unknown blueprint command")
            }
            guard command.isAtEnd else {throw DecodingError.dataCorruptedError(in:command,debugDescription:"Extra blueprint coordinates")}
        }
        self.path=path
    }
}

struct KeyboardBlueprint:Decodable {
    let geometry:[KeyPosition]
    let casePaths:[BlueprintPath]
    let keyPaths:[BlueprintPath]
    let keyPathsLocal:[BlueprintPath]
    let detailPaths:[BlueprintPath]?
    enum CodingKeys:String,CodingKey {
        case geometry,casePaths="case_paths",keyPaths="key_paths",keyPathsLocal="key_paths_local",detailPaths="detail_paths"
    }
    static let all:[String:Self] = {
        #if SWIFT_PACKAGE
        let url=Bundle.main.url(forResource:"KeyboardBlueprints",withExtension:"json") ?? Bundle.module.url(forResource:"KeyboardBlueprints",withExtension:"json")
        #else
        let url=Bundle.main.url(forResource:"KeyboardBlueprints",withExtension:"json")
        #endif
        guard let url else {preconditionFailure("Keyboard blueprint data is missing from the app bundle.")}
        do {return try JSONDecoder().decode([String:Self].self,from:Data(contentsOf:url))}
        catch {preconditionFailure("Invalid keyboard blueprint data: \(error)")}
    }()
    static func profile(for geometry:[KeyPosition],model hint:String? = nil)->Self? {
        let model:String
        switch geometry.count {case 52:model=hint=="wireless_voyager" ? "wireless_voyager":"voyager";case 72:model="moonlander";case 76:model="ergodox";default:return nil}
        guard let profile=all[model],zip(profile.geometry,geometry).allSatisfy({$0.identity==$1.identity}) else {return nil}
        return profile
    }
    static func geometry(for geometry:[KeyPosition],model:String? = nil)->[KeyPosition] {profile(for:geometry,model:model)?.geometry ?? geometry}
}
