// state is one value, actions are plain data, the reducer is pure, and history is free
struct Todo { let key: Int; let text: String; let done: Bool }

enum Filter { case everything, active, completed }

struct Todos {
    let items: [Todo]
    let filter: Filter
    let nextKey: Int
    var visible: [Todo] { items.filter { shows(filter, $0) } }
    var remaining: Int { items.filter { !$0.done }.count }
}

enum Action { case add(String), toggle(Int), show(Filter), clearCompleted }

func shows(_ filter: Filter, _ todo: Todo) -> Bool {
    switch filter {
    case .everything: return true
    case .active: return !todo.done
    case .completed: return todo.done
    }
}

func update(_ state: Todos, _ action: Action) -> Todos {
    switch action {
    case let .add(text):
        return Todos(items: state.items + [Todo(key: state.nextKey, text: text, done: false)], filter: state.filter, nextKey: state.nextKey + 1)
    case let .toggle(key):
        return Todos(items: state.items.map { $0.key == key ? Todo(key: $0.key, text: $0.text, done: !$0.done) : $0 }, filter: state.filter, nextKey: state.nextKey)
    case let .show(filter):
        return Todos(items: state.items, filter: filter, nextKey: state.nextKey)
    case .clearCompleted:
        return Todos(items: state.items.filter { !$0.done }, filter: state.filter, nextKey: state.nextKey)
    }
}

func describe(_ state: Todos) -> String {
    "\(state.remaining) left [\(state.visible.map(\.text).joined(separator: ", "))]"
}

let actions: [Action] = [.add("write spec"), .add("read redux docs"), .toggle(1), .show(.active), .clearCompleted]
let first = create(start: Todos(items: [], filter: .everything, nextKey: 1), update: update)
let session = actions.reduce(first) { current, action in current.send(action) }
for state in session.history { print(describe(state)) }
print("rewound to 2: \(describe(session.rewound(2).state))")
