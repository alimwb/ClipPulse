import AppKit
import CoreGraphics
import Foundation

let rgb = CGColorSpace(name: CGColorSpace.sRGB)!
func ink(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: r, green: g, blue: b, alpha: a)
}

func rounded(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat, _ radius: CGFloat) -> CGPath {
    CGPath(roundedRect: CGRect(x: x, y: y, width: width, height: height),
           cornerWidth: radius, cornerHeight: radius, transform: nil)
}

func makeIcon(size: Int) -> Data {
    let c = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8,
                      bytesPerRow: size * 4, space: rgb,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let scale = CGFloat(size) / 1024
    c.scaleBy(x: scale, y: scale)
    let tile = rounded(102, 102, 820, 820, 204)

    c.saveGState()
    c.setShadow(offset: CGSize(width: 0, height: -19), blur: 45, color: ink(0.13, 0.10, 0.37, 0.42))
    c.setFillColor(ink(0.25, 0.21, 0.68))
    c.addPath(tile)
    c.fillPath()
    c.restoreGState()

    c.saveGState()
    c.addPath(tile)
    c.clip()
    let base = CGGradient(colorsSpace: rgb, colors: [ink(0.37, 0.28, 0.90), ink(0.20, 0.17, 0.58), ink(0.12, 0.11, 0.34)] as CFArray,
                          locations: [0, 0.52, 1])!
    c.drawLinearGradient(base, start: CGPoint(x: 200, y: 920), end: CGPoint(x: 822, y: 102),
                         options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    let glow = CGGradient(colorsSpace: rgb, colors: [ink(0.31, 0.69, 0.99, 0.46), ink(0.31, 0.69, 0.99, 0)] as CFArray,
                          locations: [0, 1])!
    c.drawRadialGradient(glow, startCenter: CGPoint(x: 822, y: 835), startRadius: 0,
                         endCenter: CGPoint(x: 822, y: 835), endRadius: 520, options: [])
    c.restoreGState()

    c.addPath(rounded(104, 104, 816, 816, 202))
    c.setLineWidth(4)
    c.setStrokeColor(ink(0.86, 0.86, 1, 0.25))
    c.strokePath()

    let paper = rounded(311, 277, 402, 429, 79)
    c.saveGState()
    c.setShadow(offset: CGSize(width: 0, height: -14), blur: 30, color: ink(0.08, 0.07, 0.27, 0.45))
    c.addPath(paper)
    c.setFillColor(ink(0.16, 0.12, 0.51, 0.52))
    c.fillPath()
    c.restoreGState()
    c.addPath(paper)
    c.setStrokeColor(ink(0.98, 0.98, 1))
    c.setLineWidth(35)
    c.strokePath()

    let clasp = rounded(424, 665, 176, 88, 42)
    c.addPath(clasp)
    c.setFillColor(ink(0.96, 0.97, 1))
    c.fillPath()
    c.addPath(rounded(464, 698, 96, 23, 11.5))
    c.setFillColor(ink(0.40, 0.33, 0.82))
    c.fillPath()

    let wave = CGMutablePath()
    wave.move(to: CGPoint(x: 384, y: 481))
    wave.addLines(between: [CGPoint(x: 427, y: 481), CGPoint(x: 474, y: 552),
                            CGPoint(x: 525, y: 431), CGPoint(x: 569, y: 505),
                            CGPoint(x: 623, y: 505)])
    c.addPath(wave)
    c.setStrokeColor(ink(0.42, 0.98, 0.85))
    c.setLineWidth(30)
    c.setLineCap(.round)
    c.setLineJoin(.round)
    c.strokePath()

    return NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
}

func bigEndianSize(_ count: Int) -> Data {
    var value = UInt32(count).bigEndian
    return withUnsafeBytes(of: &value) { Data($0) }
}

let args = CommandLine.arguments
guard args.count == 3 else { fatalError("Usage: draw-icon <brand.png> <application.icns>") }

let entries = [("icp4", 16), ("icp5", 32), ("icp6", 64), ("ic07", 128), ("ic08", 256),
               ("ic09", 512), ("ic10", 1024), ("ic11", 32), ("ic12", 64), ("ic13", 256), ("ic14", 512)]
let pngs = Dictionary(uniqueKeysWithValues: Set(entries.map { $0.1 }).map { ($0, makeIcon(size: $0)) })
var body = Data()
for (type, size) in entries {
    let png = pngs[size]!
    body.append(Data(type.utf8))
    body.append(bigEndianSize(png.count + 8))
    body.append(png)
}
var icns = Data("icns".utf8)
icns.append(bigEndianSize(body.count + 8))
icns.append(body)

try pngs[256]!.write(to: URL(fileURLWithPath: args[1]))
try icns.write(to: URL(fileURLWithPath: args[2]))
