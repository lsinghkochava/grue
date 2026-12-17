// Renders the Zed Next app icon: `swift script/render-zed-next-icon.swift <caret|cards|chevron> <out.png> [pixels]`.
import AppKit
import SwiftUI

func hex(_ value: UInt32, _ alpha: Double = 1) -> Color {
    Color(
        red: Double((value >> 16) & 0xFF) / 255,
        green: Double((value >> 8) & 0xFF) / 255,
        blue: Double(value & 0xFF) / 255
    ).opacity(alpha)
}

let markGradient = LinearGradient(
    colors: [hex(0xE8F0FE), hex(0x8AB4F8), hex(0x3B78E7)],
    startPoint: .topTrailing, endPoint: .bottomLeading)

struct Caret: View {
    var width: CGFloat = 76
    var height: CGFloat = 430

    var body: some View {
        Capsule()
            .fill(markGradient)
            .frame(width: width, height: height)
            .shadow(color: hex(0x8AB4F8, 0.75), radius: width * 0.75)
    }
}

/// A caret caught mid-glide, with one soft streak of light behind it.
struct CaretMark: View {
    var body: some View {
        ZStack {
            Streak()
                .fill(
                    LinearGradient(
                        colors: [hex(0x8AB4F8, 0), hex(0x8AB4F8, 0.2), hex(0xA9C8FB, 0.8)],
                        startPoint: .leading, endPoint: .trailing)
                )
                .frame(width: 400, height: 400)
                .blur(radius: 10)
                .offset(x: -64)
            Caret(width: 96, height: 480).offset(x: 146)
        }
    }
}

struct Streak: Shape {
    func path(in rect: CGRect) -> Path {
        Path { path in
            path.move(to: CGPoint(x: rect.minX, y: rect.midY))
            path.addQuadCurve(
                to: CGPoint(x: rect.maxX, y: rect.minY), control: CGPoint(x: rect.midX, y: rect.midY - 40))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
            path.addQuadCurve(
                to: CGPoint(x: rect.minX, y: rect.midY), control: CGPoint(x: rect.midX, y: rect.midY + 40))
        }
    }
}

/// The app's own window: a sheet behind, and the editor card in front with its caret.
struct CardsMark: View {
    var body: some View {
        ZStack {
            sheet(fill: [hex(0x3B5FD0, 0.75), hex(0x1D2E80, 0.75)], rim: 0.22)
                .frame(width: 430, height: 330)
                .offset(x: 66, y: -84)
            sheet(fill: [hex(0xE8F0FE), hex(0x8AB4F8)], rim: 0.6)
                .frame(width: 470, height: 350)
                .shadow(color: hex(0x060708, 0.55), radius: 40, y: 18)
                .offset(x: -36, y: 62)
            HStack(spacing: 34) {
                Capsule().fill(hex(0x0B57D0)).frame(width: 46, height: 190)
                VStack(alignment: .leading, spacing: 36) {
                    Capsule().fill(hex(0x0B57D0, 0.42)).frame(width: 218, height: 34)
                    Capsule().fill(hex(0x0B57D0, 0.26)).frame(width: 138, height: 34)
                }
            }
            .offset(x: -40, y: 62)
        }
    }

    func sheet(fill: [Color], rim: Double) -> some View {
        RoundedRectangle(cornerRadius: 70, style: .continuous)
            .fill(LinearGradient(colors: fill, startPoint: .top, endPoint: .bottom))
            .overlay(
                RoundedRectangle(cornerRadius: 70, style: .continuous)
                    .strokeBorder(.white.opacity(rim), lineWidth: 5))
    }
}

/// A prompt: a small chevron, then a tall caret waiting for the next thing.
struct ChevronMark: View {
    var body: some View {
        ZStack {
            Path { path in
                path.move(to: CGPoint(x: 0, y: 0))
                path.addLine(to: CGPoint(x: 132, y: 126))
                path.addLine(to: CGPoint(x: 0, y: 252))
            }
            .stroke(hex(0x8AB4F8), style: StrokeStyle(lineWidth: 66, lineCap: .round, lineJoin: .round))
            .frame(width: 132, height: 252)
            .offset(x: -132)
            Caret(width: 84, height: 480).offset(x: 128)
        }
    }
}

struct Icon: View {
    let mark: String

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 186, style: .continuous)
                .fill(
                    RadialGradient(
                        colors: [hex(0x2A44B8), hex(0x1D2E80), hex(0x060708)],
                        center: UnitPoint(x: 0.5, y: 0.62), startRadius: 20, endRadius: 560)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 186, style: .continuous)
                        .strokeBorder(
                            LinearGradient(
                                colors: [.white.opacity(0.22), .white.opacity(0.04)],
                                startPoint: .top, endPoint: .bottom), lineWidth: 4)
                )
                .frame(width: 824, height: 824)
            switch mark {
            case "caret": CaretMark()
            case "cards": CardsMark()
            case "chevron": ChevronMark()
            default: fatalError("unknown mark \(mark)")
            }
        }
        .frame(width: 1024, height: 1024)
    }
}

guard CommandLine.arguments.count >= 3 else {
    fatalError("usage: render-zed-next-icon.swift <caret|cards|chevron> <out.png> [pixels]")
}
let pixels = CommandLine.arguments.count > 3 ? Int(CommandLine.arguments[3])! : 1024

MainActor.assumeIsolated {
    let renderer = ImageRenderer(content: Icon(mark: CommandLine.arguments[1]))
    renderer.scale = CGFloat(pixels) / 1024
    guard let image = renderer.cgImage,
        let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    else { fatalError("rendering failed") }
    try! png.write(to: URL(fileURLWithPath: CommandLine.arguments[2]))
}
