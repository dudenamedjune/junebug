// state is one value, actions are plain data, the reducer is pure, and history is free
import * as store from "./store.ts";

type Todo = { readonly key: number; readonly text: string; readonly done: boolean };
type Filter = "everything" | "active" | "completed";
type Todos = { readonly items: readonly Todo[]; readonly filter: Filter; readonly nextKey: number };
type Action =
  | { readonly type: "add"; readonly text: string }
  | { readonly type: "toggle"; readonly key: number }
  | { readonly type: "show"; readonly filter: Filter }
  | { readonly type: "clearCompleted" };

function shows(filter: Filter, todo: Todo): boolean {
  switch (filter) {
    case "everything": return true;
    case "active": return !todo.done;
    case "completed": return todo.done;
  }
}

const visible = (state: Todos) => state.items.filter((todo) => shows(state.filter, todo));
const remaining = (state: Todos) => state.items.filter((todo) => !todo.done).length;

function update(state: Todos, action: Action): Todos {
  switch (action.type) {
    case "add": return { ...state, items: [...state.items, { key: state.nextKey, text: action.text, done: false }], nextKey: state.nextKey + 1 };
    case "toggle": return { ...state, items: state.items.map((todo) => (todo.key === action.key ? { ...todo, done: !todo.done } : todo)) };
    case "show": return { ...state, filter: action.filter };
    case "clearCompleted": return { ...state, items: state.items.filter((todo) => !todo.done) };
  }
}

const describe = (state: Todos) => `${remaining(state)} left [${visible(state).map((todo) => todo.text).join(", ")}]`;

const actions: Action[] = [
  { type: "add", text: "write spec" },
  { type: "add", text: "read redux docs" },
  { type: "toggle", key: 1 },
  { type: "show", filter: "active" },
  { type: "clearCompleted" },
];
const first = store.create<Todos, Action>({ items: [], filter: "everything", nextKey: 1 }, update);
const session = actions.reduce((current, action) => store.send(current, action), first);
for (const state of store.history(session)) console.log(describe(state));
console.log(`rewound to 2: ${describe(store.state(store.rewound(session, 2)))}`);
