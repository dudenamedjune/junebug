// swift-style protocols and value structs; derived values are computed, never stored
import Foundation

protocol Shape {
    var area: Double { get }
    var name: String { get }
}
extension Shape {
    func describe() -> String { "\(name) with area \(String(format: "%.2f", area))" }
}

struct Circle: Shape {
    let radius: Double
    var area: Double { 3.14159 * radius * radius }
    var name: String { "circle" }
}

struct Rect: Shape {
    let width: Double
    let height: Double
    var area: Double { width * height }
    var name: String { width == height ? "square" : "rect" }
}

func biggest<T>(_ shapes: [T]) -> T? where T == any Shape {
    shapes.sorted { $0.area < $1.area }.last
}

let shapes: [any Shape] = [Circle(radius: 1), Rect(width: 2, height: 3), Rect(width: 2, height: 2)]
for shape in shapes { print(shape.describe()) }
let big = biggest(shapes)
print("biggest: \(big.map { $0.name } ?? "none")")
