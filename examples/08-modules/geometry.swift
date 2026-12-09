// module Shapes, file geometry.swift: only public names are visible to other modules
public struct Point {
    public let x: Double
    public let y: Double
    public init(x: Double, y: Double) { self.x = x; self.y = y }
}

public func distance(_ start: Point, _ end: Point) -> Double {
    (square(start.x - end.x) + square(start.y - end.y)).squareRoot()
}

private func square(_ value: Double) -> Double {
    value * value
}
