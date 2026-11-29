import SwiftUI

struct LibraryCredit: Decodable, Identifiable {
    let id: String, name: String, version: String, license: String
    let repository: String, note: String, text: String
}
struct Credits: Decodable {
    let introduction: String
    let libraries: [LibraryCredit]
    static func load() throws -> Credits {
        guard let url = Bundle.main.url(forResource:"Acknowledgments",withExtension:"json") else {
            throw ClientError.message("Library notices are missing. Rebuild the complete KeyGuru app.")
        }
        return try JSONDecoder().decode(Credits.self,from:Data(contentsOf:url))
    }
}

struct AcknowledgmentsView: View {
    @State private var query = ""
    @State private var selected: String?
    private static let result = Result { try Credits.load() }
    var body: some View {
        switch Self.result {
        case .failure(let error):
            ContentUnavailableView("Credits unavailable",systemImage:"doc.text.magnifyingglass",description:Text(error.localizedDescription))
        case .success(let credits):
            GeometryReader { proxy in
                if proxy.size.width < 640 {
                    VStack(spacing:0) {
                        libraryList(credits).frame(height:proxy.size.height * 0.45)
                        Divider()
                        notice(credits)
                    }
                } else {
                    HSplitView {
                        libraryList(credits).frame(minWidth:220,idealWidth:260,maxWidth:300)
                        notice(credits).frame(minWidth:280)
                    }
                }
            }.background(Theme.canvas)
        }
    }
    private func libraryList(_ credits:Credits)->some View {
        VStack(alignment:.leading,spacing:12) {
            Text("Made with good company.").font(.system(size:23,weight:.semibold,design:.rounded)).fixedSize(horizontal:false,vertical:true).padding(.horizontal,16).padding(.top,20)
            TextField("Search libraries",text:$query).textFieldStyle(.roundedBorder).padding(.horizontal,16).accessibilityLabel("Search libraries")
            List(credits.libraries.filter { query.isEmpty || "\($0.name) \($0.license)".localizedCaseInsensitiveContains(query) },selection:$selected) { library in
                VStack(alignment:.leading,spacing:4) {
                    Text(library.name).fontWeight(.medium)
                    Text("\(library.version) · \(library.license)").font(.caption).foregroundStyle(.secondary)
                }.padding(.vertical,4).tag(library.id)
            }.listStyle(.inset).scrollContentBackground(.hidden)
        }
    }
    private func notice(_ credits:Credits)->some View {
        ScrollView {
            VStack(alignment:.leading,spacing:16) {
                if let library = credits.libraries.first(where: { $0.id == selected }) {
                    Text(library.name).font(.system(size:26,weight:.semibold,design:.rounded))
                    Text("\(library.version) · \(library.license)").foregroundStyle(.secondary)
                    if !library.note.isEmpty { Text(library.note) }
                    if let url = URL(string:library.repository),url.scheme == "https" { Link("Project website",destination:url) }
                    Divider()
                    Text(library.text).font(.system(.body,design:.monospaced)).textSelection(.enabled)
                } else {
                    BrandMark(size:88)
                    Text("Acknowledgments").font(.system(size:26,weight:.semibold,design:.rounded))
                    Text(credits.introduction).textSelection(.enabled)
                    Text("\(credits.libraries.count) libraries and source credits").foregroundStyle(.secondary)
                }
            }.frame(maxWidth:.infinity,alignment:.leading).padding(24)
        }.frame(maxWidth:.infinity,maxHeight:.infinity)
    }
}
