// module std.store
struct Store<S, A> {
    let start: S
    let update: (S, A) -> S
    let actions: [A]

    var state: S { actions.reduce(start, update) }
    var history: [S] { actions.reduce(into: [start]) { states, action in states.append(update(states[states.count - 1], action)) } }

    func send(_ action: A) -> Store { Store(start: start, update: update, actions: actions + [action]) }
    func rewound(_ step: Int) -> Store { Store(start: start, update: update, actions: Array(actions.prefix(step))) }
}

func create<S, A>(start: S, update: @escaping (S, A) -> S) -> Store<S, A> {
    Store(start: start, update: update, actions: [])
}
