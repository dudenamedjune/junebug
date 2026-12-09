// executable target, imports module Shapes
import Foundation
import Shapes

let origin = Point(x: 0, y: 0)
let corner = Point(x: 3, y: 4)
print("distance: \(String(format: "%.1f", distance(origin, corner)))")
