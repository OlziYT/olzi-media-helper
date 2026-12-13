import CoreGraphics
import Foundation

// Inspect geometry only. No screenshots, window titles or Accessibility access.
guard CommandLine.arguments.count == 2, let pid = Int(CommandLine.arguments[1]) else {
    exit(2)
}
for _ in 0..<80 {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements],
                                          kCGNullWindowID) as? [[String: Any]] ?? []
    for window in list {
        guard window[kCGWindowOwnerPID as String] as? Int == pid,
              window[kCGWindowLayer as String] as? Int == 0,
              let bounds = window[kCGWindowBounds as String] as? [String: Any],
              let width = bounds["Width"] as? Double,
              let height = bounds["Height"] as? Double,
              width >= 375, height >= 350 else { continue }
        print("Visible settings window at \(width) x \(height) points.")
        exit(0)
    }
    Thread.sleep(forTimeInterval: 0.25)
}
print("No visible settings window for the test process.")
exit(1)
