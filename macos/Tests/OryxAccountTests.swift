import Foundation
import Security
import XCTest
@testable import KeyGuru

final class OryxAccountTests:XCTestCase {
    @MainActor func testKeychainRestoreKeepsTheInterfaceResponsiveAndRequiresExplicitPermission() async {
        let started=expectation(description:"Keychain read started")
        started.assertForOverFulfill=true
        let release=DispatchSemaphore(value:0)
        let account=OryxAccount(readSession:{interactive in
            XCTAssertFalse(interactive)
            started.fulfill()
            _=release.wait(timeout:.now()+2)
            return (errSecInteractionNotAllowed,nil)
        })
        let restoration=Task{await account.restore()}
        await fulfillment(of:[started],timeout:1)
        XCTAssertTrue(account.busy)
        await account.restore() // A second view must not launch another Keychain read.
        release.signal()
        await restoration.value
        XCTAssertFalse(account.busy)
        XCTAssertTrue(account.needsKeychainAccess)
        XCTAssertNotNil(account.error)
        XCTAssertNil(account.token)
        await account.restore() // Returning to Studio must not retry a denied read.
    }
    @MainActor func testOnlyAnExplicitRestoreRetriesAfterAccessIsDenied() async {
        let automatic=expectation(description:"One automatic restore")
        let explicit=expectation(description:"One user-requested restore")
        automatic.assertForOverFulfill=true;explicit.assertForOverFulfill=true
        let account=OryxAccount(readSession:{interactive in
            (interactive ? explicit:automatic).fulfill()
            return (errSecInteractionRequired,nil)
        })
        await account.restore()
        XCTAssertTrue(account.needsKeychainAccess)
        await account.restore()
        await account.restore(interactive:true)
        await account.restore()
        await fulfillment(of:[automatic,explicit],timeout:1)
        XCTAssertFalse(account.busy)
        XCTAssertNil(account.token)
    }
}
