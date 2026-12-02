import EPRAppUI
import Foundation
import SwiftUI

/// The iOS app: a thin shell around EPRAppUI (spec/mobile-apps/index.md §2). NOT FOR CLINICAL USE.
@main
struct ElectronicPatientRecordApp: App {
    @Environment(\.scenePhase) private var scenePhase

    init() {
        // Spec privacy requirement: never write HTTP responses or patient data to URLCache on disk.
        URLCache.shared = URLCache(memoryCapacity: 0, diskCapacity: 0)
    }

    var body: some Scene {
        WindowGroup {
            ZStack {
                HomeView()
                // Hide patient content in the iOS app switcher and when backgrounded.
                if scenePhase != .active {
                    Color(.systemBackground)
                        .ignoresSafeArea()
                        .accessibilityHidden(true)
                }
            }
        }
    }
}
