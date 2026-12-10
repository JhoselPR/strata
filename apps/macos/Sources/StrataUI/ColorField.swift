import SwiftUI
import StrataKit

/// The continuous colour field (spec §5.6.2): hue left to right, vivid at the top and soft at
/// the bottom, drawn with the lightness of the mode on screen. The guide dots are only visual;
/// any point can be chosen.
struct ColorField: View {
    typealias Position = (hue: Double, vividness: Double)

    /// The colours shown as points; the first is the main one.
    let points: [ThemeColor]
    let dark: Bool
    /// A drag of point `index`: its new position and the change since the last call.
    var onDrag: (_ index: Int, _ position: Position, _ delta: Position) -> Void
    /// The gesture ended.
    var onEnd: () -> Void

    static let columns = 22, rows = 11
    private static let mainSize: CGFloat = 38, secondarySize: CGFloat = 22

    @State private var dragging: Int?
    @State private var last: Position?

    var body: some View {
        GeometryReader { geo in
            let size = geo.size
            ZStack(alignment: .topLeading) {
                Canvas { ctx, size in
                    for c in 0..<Self.columns {
                        for r in 0..<Self.rows {
                            let h: Double = (Double(c) + 0.5) / Double(Self.columns) * 360
                            let v: Double = Double(r) / Double(Self.rows - 1)
                            let p = Self.point((h, v), in: size)
                            let rect = CGRect(x: p.x - 3, y: p.y - 3, width: 6, height: 6)
                            ctx.fill(Path(ellipseIn: rect), with: .color(Color(ThemeColor.field(hue: h, vividness: v).rgb(dark: dark))))
                        }
                    }
                }
                ForEach(Array(points.enumerated()).reversed(), id: \.offset) { index, color in
                    let d = index == 0 ? Self.mainSize : Self.secondarySize
                    let p = Self.point(color.fieldPosition, in: size)
                    Circle()
                        .fill(Color(color.rgb(dark: dark)))
                        .overlay(Circle().strokeBorder(.white, lineWidth: 3))
                        .shadow(color: .black.opacity(0.25), radius: 3, y: 1)
                        .frame(width: d, height: d)
                        .scaleEffect(dragging == index ? 1.08 : 1)
                        .animation(.spring(duration: 0.25), value: dragging)
                        .position(p)
                        .allowsHitTesting(false)
                }
            }
            .contentShape(Rectangle())
            .gesture(drag(in: size))
        }
        .frame(height: 150)
        .background(RoundedRectangle(cornerRadius: 12).fill(Color.primary.opacity(0.05)))
        .clipShape(RoundedRectangle(cornerRadius: 12))
        .accessibilityElement()
        .accessibilityLabel(L("Color field"))
    }

    private func drag(in size: CGSize) -> some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { g in
                let pos = Self.position(g.location, in: size)
                if dragging == nil {
                    // Grab the nearest point under the pointer; elsewhere, the main one jumps there.
                    dragging = hit(g.startLocation, in: size) ?? 0
                    last = dragging.map { points[$0].fieldPosition }
                }
                guard let index = dragging, let prev = last else { return }
                onDrag(index, pos, (pos.hue - prev.hue, pos.vividness - prev.vividness))
                last = pos
            }
            .onEnded { _ in
                dragging = nil
                last = nil
                onEnd()
            }
    }

    private func hit(_ location: CGPoint, in size: CGSize) -> Int? {
        var best: (index: Int, distance: CGFloat)?
        for (i, c) in points.enumerated() {
            let p = Self.point(c.fieldPosition, in: size)
            let distance = hypot(p.x - location.x, p.y - location.y)
            let reach: CGFloat = (i == 0 ? Self.mainSize : Self.secondarySize) / 2 + 4
            if distance <= reach, distance < (best?.distance ?? .infinity) { best = (i, distance) }
        }
        return best?.index
    }

    static func point(_ p: Position, in size: CGSize) -> CGPoint {
        let x: CGFloat = CGFloat(p.hue / 360) * size.width
        let y: CGFloat = 8 + CGFloat(p.vividness) * (size.height - 16)
        return CGPoint(x: x, y: y)
    }

    static func position(_ location: CGPoint, in size: CGSize) -> Position {
        let x: CGFloat = min(max(location.x, 0), size.width - 0.001)
        let y: CGFloat = min(max(location.y - 8, 0), size.height - 16)
        let hue = Double(x / max(size.width, 1)) * 360
        let vividness = Double(y / max(size.height - 16, 1))
        return (hue, vividness)
    }
}
