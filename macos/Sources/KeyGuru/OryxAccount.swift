import Foundation
import Security
import SwiftUI

struct OryxLibraryLayout: Decodable, Identifiable {
    let title: String, hashId: String, geometry: String
    let revisions: [Revision]?
    var id: String { hashId }
    struct Revision: Decodable { let title: String?, hashId: String }
}

@MainActor final class OryxAccount: ObservableObject {
    @Published var name: String?
    @Published var layouts: [OryxLibraryLayout] = []
    @Published var busy = false
    @Published var error: String?
    @Published var needsOTP = false
    @Published var needsKeychainAccess = false
    private(set) var token: String?
    private var remember = false
    private var attemptedRestore = false
    private let readSession:@Sendable (Bool)->(OSStatus,String?)
    nonisolated private static var keychain:[String:Any] {[kSecClass as String:kSecClassGenericPassword,
        kSecAttrService as String:"io.keyguru.oryx",kSecAttrAccount as String:"session"]}

    init(readSession:@escaping @Sendable (Bool)->(OSStatus,String?) = {OryxAccount.readSavedSession(interactive:$0)}) {self.readSession=readSession}

    nonisolated private static func readSavedSession(interactive:Bool)->(OSStatus,String?) {
        var interactionAllowed:DarwinBoolean=true
        if !interactive {
            let status=SecKeychainGetUserInteractionAllowed(&interactionAllowed)
            guard status == errSecSuccess else{return (status,nil)}
            let disabled=SecKeychainSetUserInteractionAllowed(false)
            guard disabled == errSecSuccess else{return (disabled,nil)}
        }
        defer {if !interactive {_ = SecKeychainSetUserInteractionAllowed(interactionAllowed.boolValue)}}
        var query = Self.keychain
        // Login Keychain ACL dialogs also require the legacy interaction flag above.
        if !interactive {query[kSecUseAuthenticationUI as String]=kSecUseAuthenticationUIFail}
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        return (status,(item as? Data).flatMap{String(data:$0,encoding:.utf8)})
    }
    func restore(interactive:Bool = false) async {
        guard token == nil,!busy,interactive || !attemptedRestore else {return}
        attemptedRestore=true
        busy=true;error=nil;defer{busy=false}
        let readSession=self.readSession
        let (status,saved)=await Task.detached{readSession(interactive)}.value
        needsKeychainAccess=[errSecInteractionNotAllowed,errSecInteractionRequired,errSecAuthFailed,errSecUserCanceled].contains(status)
        if needsKeychainAccess {error="macOS needs your permission to restore the saved Oryx connection.";return}
        guard status == errSecSuccess,let saved else{return}
        token = saved; remember = true
        do {try await loadLibrary()}catch{self.error=error.localizedDescription}
    }
    func signIn(email: String, password: String, remember: Bool) async {
        guard !busy else{return}
        busy = true; error = nil; defer { busy = false }
        token=nil;needsOTP=false
        do {
            let data = try await request("query($email:String!,$password:String!){loginWithEmail(email:$email,password:$password){token user{name has2fa needs2fa}}}", variables: ["email":email,"password":password])
            guard let login = data["loginWithEmail"] as? [String:Any], let value = login["token"] as? String, !value.isEmpty, value.count < 16000 else { throw ClientError.message("Oryx did not return a session. Check your sign-in details.") }
            token = value; self.remember = remember
            let user = login["user"] as? [String:Any]
            needsOTP = user?["needs2fa"] as? Bool == true
            if needsOTP && user?["has2fa"] as? Bool != true {token=nil;needsOTP=false;throw ClientError.message("Complete two-factor setup on Oryx, then sign in again.")}
            if !needsOTP { try await saveSession(); try await loadLibrary() }
        } catch { self.error = error.localizedDescription }
    }
    func verify(_ otp: String) async {
        guard !busy else{return}
        busy = true; error = nil; defer { busy = false }
        do {
            let data = try await request("mutation($otp:String!){otpChallenge(otp:$otp){status}}", variables:["otp":otp])
            guard (data["otpChallenge"] as? [String:Any])?["status"] as? Bool == true else { throw ClientError.message("That verification code was not accepted.") }
            needsOTP = false; try await saveSession(); try await loadLibrary()
        } catch { self.error = error.localizedDescription }
    }
    func refresh() async {
        guard !busy else{return}
        busy = true; error = nil; defer { busy = false }
        do { try await loadLibrary() } catch { self.error = error.localizedDescription }
    }
    func latestRevision(layout:String,geometry:String) async throws -> String {
        let data=try await request("query($id:String!,$geometry:String){layout(hashId:$id,revisionId:\"latest\",geometry:$geometry){revision{hashId}}}",variables:["id":layout,"geometry":geometry])
        guard let layout=data["layout"] as? [String:Any],let revision=layout["revision"] as? [String:Any],let id=revision["hashId"] as? String else {throw ClientError.message("This Oryx layout is unavailable. Connect your account if it is private.")}
        return id
    }
    func disconnect() async {
        guard !busy else{return}
        busy=true;defer{busy=false}
        let status=await Task.detached{SecItemDelete(Self.keychain as CFDictionary)}.value
        guard status == errSecSuccess || status == errSecItemNotFound else {error="macOS could not remove the saved Oryx connection (\(status)). Try disconnecting again.";return}
        token = nil; name = nil; layouts = []; needsOTP = false; needsKeychainAccess=false;error = nil
    }
    private func saveSession() async throws {
        let remember=self.remember,token=self.token
        try await Task.detached {
            if !remember {
                let status=SecItemDelete(Self.keychain as CFDictionary)
                guard status == errSecSuccess || status == errSecItemNotFound else {throw ClientError.message("macOS could not remove the previously saved connection (\(status)).")}
                return
            }
            guard let token else { return }
            var update = Self.keychain
            update[kSecValueData as String] = Data(token.utf8)
            update[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let status = SecItemUpdate(Self.keychain as CFDictionary, [kSecValueData as String:Data(token.utf8)] as CFDictionary)
            let saved = status == errSecItemNotFound ? SecItemAdd(update as CFDictionary, nil) : status
            guard saved == errSecSuccess else { throw ClientError.message("macOS could not save this Oryx session in Keychain (\(saved)). You can connect without remembering it.") }
        }.value
        needsKeychainAccess=false
    }
    private func loadLibrary() async throws {
        let data = try await request("{currentUser{name needs2fa} myLayouts{title hashId geometry revisions{title hashId}}}")
        guard let user = data["currentUser"] as? [String:Any], let userName = user["name"] as? String else { throw ClientError.message("Your Oryx session expired. Disconnect and sign in again.") }
        guard user["needs2fa"] as? Bool != true else { needsOTP = true; return }
        let bytes = try JSONSerialization.data(withJSONObject:data["myLayouts"] ?? [])
        layouts = try JSONDecoder().decode([OryxLibraryLayout].self, from:bytes); name = userName
    }
    private func request(_ query: String, variables: [String:Any] = [:]) async throws -> [String:Any] {
        var request = URLRequest(url:URL(string:"https://oryx.zsa.io/graphql")!)
        request.httpMethod = "POST"; request.timeoutInterval = 15
        request.setValue("application/json", forHTTPHeaderField:"Content-Type")
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField:"Authorization") }
        request.httpBody = try JSONSerialization.data(withJSONObject:["query":query,"variables":variables])
        let session = URLSession(configuration:.ephemeral)
        defer { session.invalidateAndCancel() }
        let (bytes, response) = try await session.data(for:request)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode), bytes.count <= 2_000_000 else { throw ClientError.message("Oryx could not complete the request. Try again shortly.") }
        let result = try JSONSerialization.jsonObject(with:bytes) as? [String:Any]
        if let errors = result?["errors"] as? [[String:Any]], !errors.isEmpty { throw ClientError.message(errors.compactMap{$0["message"] as? String}.joined(separator:"\n")) }
        guard let data = result?["data"] as? [String:Any] else { throw ClientError.message("Oryx returned an unexpected response.") }
        return data
    }
}

struct OryxLibraryView: View {
    @ObservedObject var account: OryxAccount
    let importLayout: (OryxLibraryLayout) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var email = ""
    @State private var password = ""
    @State private var otp = ""
    @State private var search = ""
    @State private var remember = false
    var body: some View {
        VStack(alignment:.leading, spacing:20) {
            HStack { Label("Oryx Library",systemImage:"cloud").font(.title2.bold()); Spacer(); Button("Done") { dismiss() } }
            Group {
            if let name = account.name {
                HStack {Text("Connected as \(name)");Spacer();Button("Disconnect") {Task{await account.disconnect()}} }
                TextField("Find a layout",text:$search).textFieldStyle(.roundedBorder)
                List(account.layouts.filter {search.isEmpty || $0.title.localizedStandardContains(search)}) { layout in
                    HStack {
                        VStack(alignment:.leading,spacing:3) {Text(layout.title).fontWeight(.medium);Text(layout.geometry).font(.caption).foregroundStyle(.secondary)}
                        Spacer()
                        Button("Import Latest") {importLayout(layout);dismiss()}
                    }.padding(.vertical,5)
                }
                Button {Task {await account.refresh()}} label:{Label("Refresh Library",systemImage:"arrow.clockwise")}
                Text("Import a revision to edit on this Mac. Build in Layout Studio to sync changes to the same Oryx layout and download its firmware.").font(.callout).foregroundStyle(.secondary)
            } else if account.needsOTP {
                Text("Enter your Oryx verification code.")
                TextField("Verification code",text:$otp).textFieldStyle(.roundedBorder).onSubmit {verify()}
                Button("Verify",action:verify).buttonStyle(.borderedProminent)
                Button("Back to Sign In") {Task{await account.disconnect()}}
            } else {
                Text("Bring your Oryx layouts into KeyGuru.").font(.headline)
                if account.needsKeychainAccess {Button("Restore Saved Connection…"){Task{await account.restore(interactive:true)}}}
                TextField("Email",text:$email).textFieldStyle(.roundedBorder).textContentType(.username)
                SecureField("Password",text:$password).textFieldStyle(.roundedBorder).onSubmit {signIn()}
                Toggle("Remember this connection in macOS Keychain",isOn:$remember)
                Button("Connect to Oryx",action:signIn).buttonStyle(.borderedProminent).disabled(email.isEmpty || password.isEmpty)
                Link("Sign in with Google or GitHub on Oryx",destination:URL(string:"https://configure.zsa.io/sign-in")!)
                Text("Use an Oryx email and password here. Social sign-in currently remains on the website.").font(.callout).foregroundStyle(.secondary)
                Spacer()
            }
            }.disabled(account.busy)
            if account.busy {ProgressView().controlSize(.small)}
            if let error=account.error {Label(error,systemImage:"exclamationmark.triangle").foregroundStyle(.red).textSelection(.enabled)}
        }.padding(24).frame(width:490,height:530).tint(Theme.action)
        .task {await account.restore()}
    }
    private func signIn() {let secret=password;password="";Task {await account.signIn(email:email,password:secret,remember:remember)}}
    private func verify() {let value=otp;otp="";Task {await account.verify(value)}}
}
