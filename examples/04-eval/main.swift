// a recursive enum, exhaustive match, and errors that travel with try
indirect enum Expr {
    case num(value: Int)
    case neg(inner: Expr)
    case add(left: Expr, right: Expr)
    case mul(left: Expr, right: Expr)
    case div(left: Expr, right: Expr)
}

enum EvalError: Error {
    case divByZero
}

func eval(_ expr: Expr) throws -> Int {
    switch expr {
    case let .num(value): return value
    case let .neg(inner): return -(try eval(inner))
    case let .add(left, right): return try eval(left) + eval(right)
    case let .mul(left, right): return try eval(left) * eval(right)
    case let .div(left, right):
        let divisor = try eval(right)
        guard divisor != 0 else { throw EvalError.divByZero }
        return try eval(left) / divisor
    }
}

func render(_ expr: Expr) -> String {
    switch expr {
    case let .num(value): return value < 0 ? "(\(value))" : "\(value)"
    case let .neg(inner): return "-\(render(inner))"
    case let .add(left, right): return "(\(render(left)) + \(render(right)))"
    case let .mul(left, right): return "\(render(left)) * \(render(right))"
    case let .div(left, right): return "\(render(left)) / \(render(right))"
    }
}

let sum = Expr.add(left: .num(value: 2), right: .num(value: 3))
let sample = Expr.mul(left: sum, right: .neg(inner: .num(value: 4)))
let zero = Expr.add(left: .num(value: 2), right: .num(value: -2))
let broken = Expr.div(left: .num(value: 1), right: zero)
for expr in [sample, broken] {
    do {
        print("\(render(expr)) = \(try eval(expr))")
    } catch {
        print("\(render(expr)) = error: division by zero")
    }
}
