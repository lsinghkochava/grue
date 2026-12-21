// Renders the flat Zed Next app icon: `swift script/render-zed-next-icon.swift <out.png> [pixels]`.
// Shapes match the welcome page's `AppMark` (crates/workspace/src/welcome.rs) on a 1024 grid.
import AppKit
import SwiftUI

func hex(_ value: UInt32) -> Color {
    Color(
        red: Double((value >> 16) & 0xFF) / 255,
        green: Double((value >> 8) & 0xFF) / 255,
        blue: Double(value & 0xFF) / 255)
}

struct Chevron: Shape {
    func path(in _: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: 330, y: 380))
        path.addLine(to: CGPoint(x: 470, y: 512))
        path.addLine(to: CGPoint(x: 330, y: 644))
        return path
    }
}

struct Icon: View {
    var body: some View {
        ZStack(alignment: .topLeading) {
            RoundedRectangle(cornerRadius: 185, style: .continuous)
                .fill(hex(0x1E1F22))
                .frame(width: 824, height: 824)
                .offset(x: 100, y: 100)
            Chevron()
                .stroke(hex(0x8AB4F8), style: StrokeStyle(lineWidth: 84, lineCap: .round, lineJoin: .round))
                .frame(width: 1024, height: 1024)
            Capsule()
                .fill(Color.white)
                .frame(width: 84, height: 364)
                .offset(x: 610, y: 330)
        }
        .frame(width: 1024, height: 1024, alignment: .topLeading)
    }
}

guard CommandLine.arguments.count >= 2 else {
    fatalError("usage: render-zed-next-icon.swift <out.png> [pixels]")
}
let pixels = CommandLine.arguments.count > 2 ? Int(CommandLine.arguments[2])! : 1024

MainActor.assumeIsolated {
    let renderer = ImageRenderer(content: Icon())
    renderer.scale = CGFloat(pixels) / 1024
    guard let image = renderer.cgImage,
        let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    else { fatalError("rendering failed") }
    try! png.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
}
