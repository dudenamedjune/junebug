# article drop (not adopted)

Articles outside strings are removed. The grammar still requires them, so the stripped screen does not parse.

## search.jb

| with articles | without articles |
|---|---|
| `-- a searchable list. the query is the state. the rows are derived.` | `-- searchable list. query is state. rows are derived.` |
| `a book is` | `book is` |
| `  an id, text` | `  id, text` |
| `  a title, text` | `  title, text` |
| `  an author, text` | `  author, text` |
| `` | `` |
| `a search is` | `search is` |
| `  the query, text` | `  query, text` |
| `  the selected, text` | `  selected, text` |
| `` | `` |
| `an action is one of` | `action is one of` |
| `  opening, with an id` | `  opening, with id` |
| `` | `` |
| `the catalog is` | `catalog is` |
| `  river, "the river", by june` | `  river, "the river", by june` |
| `  lamp, "a lamp in the stacks", by sam` | `  lamp, "a lamp in the stacks", by sam` |
| `  salt, "salt and paper", by june` | `  salt, "salt and paper", by june` |
| `  quiet, "quiet hours", by ada` | `  quiet, "quiet hours", by ada` |
| `` | `` |
| `the books matching a query, ignoring case, are the catalog books whose title or author contains the query, or every book when the query is blank` | `books matching query, ignoring case, are catalog books whose title or author contains query, or every book when query is blank` |
| `` | `` |
| `the found books are the books matching the query` | `found books are books matching query` |
| `` | `` |
| `the status line is` | `status line is` |
| `  when no book was found: "no books match"` | `  when no book was found: "no books match"` |
| `  otherwise: "{the count} books", or "1 book" for one` | `  otherwise: "{the count} books", or "1 book" for one` |
| `` | `` |
| `the title of an id is the title of the catalog book whose id is that id, or else the id` | `title of id is title of catalog book whose id is that id, or else id` |
| `` | `` |
| `the selected line is` | `selected line is` |
| `  when nothing is selected: ""` | `  when nothing is selected: ""` |
| `  otherwise: "selected: {the title of the selected}"` | `  otherwise: "selected: {the title of the selected}"` |
| `` | `` |
| `opening a book selects it` | `opening book selects it` |
| `` | `` |
| `a search starts as` | `search starts as` |
| `  the query, ""` | `  query, ""` |
| `  the selected, ""` | `  selected, ""` |
| `the search screen shows` | `search screen shows` |
| `  the title "shelf"` | `  title "shelf"` |
| `  a field for the query, hinting "search books"` | `  field for query, hinting "search books"` |
| `    typing sets the query` | `    typing sets query` |
| `  the status line, in small print, beside the selected line` | `  status line, in small print, beside selected line` |
| `  scrolling` | `  scrolling` |
| `    each found book as a row: its title, then its author` | `    each found book as row: its title, then its author` |
| `      tapping opens it` | `      tapping opens it` |

parse: a screen file needs `the <name> screen shows`

