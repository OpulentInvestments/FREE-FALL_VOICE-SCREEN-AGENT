#!/usr/bin/env swift
// Generate the Xenode Ease macOS icon. Run from the repository root.
import AppKit

let outPath = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "app/Resources/AppIcon.icns"

func drawIcon(size px: Int) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px,
                               bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let k = CGFloat(px) / 1024
    let board = NSRect(x: 40 * k, y: 40 * k, width: 944 * k, height: 944 * k)
    NSColor(srgbRed: 23/255, green: 36/255, blue: 59/255, alpha: 1).setFill()
    NSBezierPath(roundedRect: board, xRadius: 210 * k, yRadius: 210 * k).fill()

    func stripe(_ points: [(CGFloat, CGFloat)], color: NSColor) {
        let path = NSBezierPath()
        for (i, point) in points.enumerated() {
            let p = NSPoint(x: point.0 * k, y: (1024 - point.1) * k)
            if i == 0 { path.move(to: p) } else { path.line(to: p) }
        }
        path.close()
        color.setFill()
        path.fill()
    }
    stripe([(240, 256), (412, 256), (784, 768), (612, 768)],
           color: NSColor(srgbRed: 239/255, green: 249/255, blue: 1, alpha: 1))
    stripe([(610, 256), (784, 256), (414, 768), (240, 768)],
           color: NSColor(srgbRed: 111/255, green: 227/255, blue: 194/255, alpha: 1))
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

let fm = FileManager.default
let tmpDir = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("XenodeEase-\(ProcessInfo.processInfo.processIdentifier).iconset")
try? fm.removeItem(at: tmpDir)
try fm.createDirectory(at: tmpDir, withIntermediateDirectories: true)

// iconset names: icon_<pt>x<pt>.png and the 2x variant with an "@2x" suffix.
let specs: [(String, Int)] = [16, 32, 128, 256, 512].flatMap { pt in
    [1, 2].map { scale in ("icon_\(pt)x\(pt)\(scale == 2 ? "@" + "2x" : "").png", pt * scale) }
}

for (name, px) in specs {
    let rep = drawIcon(size: px)
    let data = rep.representation(using: .png, properties: [:])!
    try data.write(to: tmpDir.appendingPathComponent(name))
}

let outURL = URL(fileURLWithPath: outPath)
try fm.createDirectory(at: outURL.deletingLastPathComponent(), withIntermediateDirectories: true)

let proc = Process()
proc.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
proc.arguments = ["-c", "icns", tmpDir.path, "-o", outURL.path]
try proc.run()
proc.waitUntilExit()
guard proc.terminationStatus == 0 else {
    fputs("iconutil failed with status \(proc.terminationStatus)\n", stderr)
    exit(1)
}

// Keep a 512px preview copy only if XENODE_EASE_ICON_PREVIEW is set.
if let preview = ProcessInfo.processInfo.environment["XENODE_EASE_ICON_PREVIEW"], !preview.isEmpty {
    try? fm.removeItem(atPath: preview)
    try fm.copyItem(at: tmpDir.appendingPathComponent("icon_512x512.png"), to: URL(fileURLWithPath: preview))
}

try? fm.removeItem(at: tmpDir)
print("wrote \(outURL.path)")
