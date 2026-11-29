import Darwin
import Foundation
import Combine
import XCTest
@testable import KeyGuru

final class ClientTests:XCTestCase {
    @MainActor func testIdenticalSnapshotsAreNotDecodedAndRepublished() async throws {
        let directory=FileManager.default.temporaryDirectory.appendingPathComponent("kg-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at:directory,withIntermediateDirectories:true)
        defer{try? FileManager.default.removeItem(at:directory)}
        let listener=socket(AF_UNIX,SOCK_STREAM,0)
        XCTAssertGreaterThanOrEqual(listener,0)
        defer{close(listener)}
        var address=sockaddr_un();address.sun_family=sa_family_t(AF_UNIX)
        let bytes=Array(directory.appendingPathComponent("control.sock").path.utf8)+[0]
        withUnsafeMutableBytes(of:&address.sun_path){$0.copyBytes(from:bytes)}
        address.sun_len=UInt8(MemoryLayout<sockaddr_un>.size)
        let bound=withUnsafePointer(to:&address){p in p.withMemoryRebound(to:sockaddr.self,capacity:1){Darwin.bind(listener,$0,socklen_t(MemoryLayout<sockaddr_un>.size))}}
        XCTAssertEqual(bound,0);XCTAssertEqual(listen(listener,3),0)
        let server=Task.detached {
            for version in ["1","1","2","1","1","2"] {
                var poller=pollfd(fd:listener,events:Int16(POLLIN),revents:0)
                guard poll(&poller,1,5000)>0 else{throw ClientError.message("No client arrived")}
                let client=accept(listener,nil,nil)
                guard client>=0 else{throw ClientError.message("Accept failed")}
                var buffer=[UInt8](repeating:0,count:128)
                _=recv(client,&buffer,buffer.count,0)
                let response=Data("{\"ok\":true,\"version\":\"\(version)\"}\n".utf8)
                let sent=response.withUnsafeBytes{send(client,$0.baseAddress,response.count,0)}
                close(client)
                guard sent==response.count else{throw ClientError.message("Response failed")}
            }
        }
        let client=ServiceClient(directory:directory)
        let (first,identity)=try await client.snapshot(after:nil)
        XCTAssertEqual(first?.version,"1")
        let (unchanged,_)=try await client.snapshot(after:identity)
        XCTAssertNil(unchanged)
        let (changed,_)=try await client.snapshot(after:identity)
        XCTAssertEqual(changed?.version,"2")
        let model=ServiceModel(client:client)
        var publications=0
        let subscription=model.objectWillChange.sink{publications += 1}
        await model.refresh()
        let firstPublications=publications
        await model.refresh()
        XCTAssertEqual(publications,firstPublications)
        await model.refresh()
        XCTAssertEqual(model.reply?.version,"2")
        XCTAssertGreaterThan(publications,firstPublications)
        subscription.cancel()
        try await server.value
    }
}
