// the elm architecture: state flows down into view, messages flow up into update
struct Model {
    var count: Int
    var step: Int
    var label: String { count < 0 ? "below zero" : "ok" }
}

enum Msg {
    case increment, decrement, setStep(Int), reset
}

func update(_ model: Model, _ msg: Msg) -> Model {
    var next = model
    switch msg {
    case .increment: next.count += model.step
    case .decrement: next.count -= model.step
    case let .setStep(step): next.step = step
    case .reset: next = Model(count: 0, step: 1)
    }
    return next
}

func view(_ model: Model) -> String {
    "count \(model.count) (step \(model.step), \(model.label))"
}

let start = Model(count: 0, step: 1)
let messages: [Msg] = [.increment, .setStep(5), .increment, .decrement, .decrement, .decrement, .reset]
let states = messages.reduce(into: [start]) { states, msg in states.append(update(states.last!, msg)) }
for model in states { print(view(model)) }
