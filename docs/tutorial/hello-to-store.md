# From hello to a store

spec: 0.2.0

sources: SPEC.md, grammar/syntax.ebnf, examples/01-hello/main.jb, examples/01-hello/expected.txt, examples/02-config/main.jb, examples/02-config/expected.txt, examples/09-store/main.jb, examples/09-store/expected.txt

- [SPEC.md](../../SPEC.md)

You will go from a printed line to a small store program.

Each step shows the program and its output.

The first steps run in the doc runner.

The last two steps parse here and match a saved output file.

## Print a line

You print one line of text.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  print("hello, world")
```

```output
hello, world
```
## Bind a total

You bind total to the sum of two numbers.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let total be 2 + 3
  print("{total}")
```

```output
5
```
## Choose a branch

You print yes when the number is greater than zero.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let n be 1
  if n > 0
    print("yes")
  else
    print("no")
```

```output
yes
```
## Walk a list

You print each word in a list.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  for each word in ["one", "two"]
    print(word)
```

```output
one
two
```
## Bind a new value

You do not change count.

You bind next from count.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let count be 0
  let next be count + 1
  print("{count}")
  print("{next}")
```

```output
0
1
```
## Read a config

The doc runner checks that this program parses.

It does not run print.

The lines below are examples/02-config/expected.txt.

The conformance suite prints that file with its TypeScript twin.

The output below matches the expected file.

```junebug witness examples/02-config/main.jb examples/02-config/expected.txt
-- parse "key = value" lines. every failure is a value.
A config error is one of these.
It can be a bad line, with the line as a whole number and the content as text.
It can be a bad number, with the line as a whole number and the content as text.

An entry has a key as text and a value as a whole number.

To describe, given the error as a config error, answer with text:
  Look at the error.
  When it is a bad line, answer "line ", followed by the line, followed by ": expected key = value, got ", followed by the content, followed by ".".
  When it is a bad number, answer "line ", followed by the line, followed by ": not a number: ", followed by the content, followed by ".".

To wanted, given the line as text, answer with yes or no:
  If the trimmed line is empty, answer no.
  If the trimmed line starts with "#", answer no.
  Answer yes.

To parse, given the number as a whole number and the content as text, answer with an entry or a config error:
  Remember the parts as the content split on "=".
  If the count of the parts is not 2, stop, because a bad line with the line as the number and the content as the content.
  Remember the raw as the trimmed item 1 of the parts.
  Remember the reading as the whole number in the raw.
  Look at the reading.
  When it is nothing, stop, because a bad number with the line as the number and the content as the raw.
  Answer an entry with the key as the trimmed item 0 of the parts and the value as the reading.

To read, given the source as text, answer with a list of an entry or a config error:
  From the lines of the source:
    Number each line.
    Keep each line where wanted of the line.
    Try parse, given the number as the index plus 1 and the content as the trimmed line.
    Call the result entries.
  Answer the entries.

Remember the good as "# limits", followed by a new line, followed by "width = 80", followed by a new line, followed by "height = 24".
Remember the bad as "width = 80", followed by a new line, followed by "depth = deep".
For each source in the list of the good and the bad:
  Look at the result of read applied to the source.
  When it works:
    From it:
      Write each entry as the key, followed by " -> ", followed by the value.
      Call the result shown.
    Say the shown joined with ", ".
  When it fails, say "error: ", followed by the result of describe applied to it.
```

```output
width -> 80, height -> 24
error: line 2: not a number: "deep"
```
- [config program](../../examples/02-config/main.jb)

## Read a store

The doc runner checks that this program parses.

It does not run the store.

The lines below are examples/09-store/expected.txt.

The conformance suite prints that file with its TypeScript twin.

The output below matches the expected file.

```junebug witness examples/09-store/main.jb examples/09-store/expected.txt
-- state is one value, actions are plain data, the reducer is pure, and history is free
-- nextKey is real state: it can't be derived once todos are cleared, or keys would be reused
use std.store

type Todo has
  key: Int
  text: Text
  done: Bool

type Filter is one of
  everything
  active
  completed

type Todos has
  items: List of Todo
  filter: Filter
  nextKey: Int
  let visible be items.filter(todo => shows(filter, todo))
  let remaining be items.filter(todo => not todo.done).count

type Action is one of
  add(text: Text)
  toggle(key: Int)
  show(filter: Filter)
  clearCompleted

to shows(filter: Filter, todo: Todo) gives Bool
  match filter
    everything => true
    active => not todo.done
    completed => todo.done

to update(state: Todos, action: Action) gives Todos
  match action
    add(text) => state with (items: state.items + [Todo(key: state.nextKey, text: text, done: false)], nextKey: state.nextKey + 1)
    toggle(key) => state with (items: state.items.map(todo => if todo.key is key then todo with (done: not todo.done) else todo))
    show(filter) => state with (filter: filter)
    clearCompleted => state with (items: state.items.filter(todo => not todo.done))

to describe(state: Todos) gives Text
  "{state.remaining} left {state.visible.map(todo => todo.text)}"

to main
  let actions be [Action.add(text: "write spec"), Action.add(text: "read redux docs"), Action.toggle(key: 1), Action.show(filter: Filter.active), Action.clearCompleted]
  let first be store.create(start: Todos(items: [], filter: Filter.everything, nextKey: 1), update: update)
  let session be actions.reduce(first, (current, action) => current.send(action))
  for each state in session.history
    print(describe(state))
  print("rewound to 2: {describe(session.rewound(2).state)}")
```

```output
0 left []
1 left [write spec]
2 left [write spec, read redux docs]
1 left [write spec, read redux docs]
1 left [read redux docs]
1 left [read redux docs]
rewound to 2: 2 left [write spec, read redux docs]
```
- [store program](../../examples/09-store/main.jb)

