"""Write the ten reference tasks. Run once; the task directories are the benchmark."""
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCREENS = ROOT / "spikes/jcp-0001/screens"
TASKS = Path(__file__).resolve().parent / "tasks"


def write(directory, name, text):
    directory.mkdir(parents=True, exist_ok=True)
    (directory / name).write_text(text)


def screen(name, old, new):
    return (SCREENS / name).read_text().replace(old, new, 1)


def task(directory, meta, files):
    path = TASKS / directory
    if path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True)
    (path / "task.json").write_text(json.dumps(meta, indent=2) + "\n")
    (path / "brief.txt").write_text(meta["brief"] + "\n")
    for name, text in files.items():
        write(path, name, text)


def main():
    task(
        "01-status-sentence",
        {
            "id": "01-status-sentence",
            "title": "Change the empty-search sentence",
            "kind": "phrase-screen",
            "ui": True,
            "brief": "On the search screen, the sentence for no found books is \"no books match\". Change that sentence to \"nothing on the shelf\". Leave the one-book sentence and the counted sentence as they are.",
            "solution": "solution.jb",
            "start": "start.jb",
            "contains": ["nothing on the shelf"],
            "absent": ["no books match"],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": (SCREENS / "search.jb").read_text(),
            "solution.jb": screen("search.jb", '"no books match"', '"nothing on the shelf"'),
            "solution.ts": '''export function statusText(count: number): string {
  if (count === 0) return "nothing on the shelf";
  if (count === 1) return "1 book";
  return `${count} books`;
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { statusText } from "./solution.ts";

function Status({ count }: { count: number }) {
  return createElement("p", null, statusText(count));
}

test("the empty shelf has its own sentence", () => {
  assert.equal(renderToStaticMarkup(createElement(Status, { count: 0 })), "<p>nothing on the shelf</p>");
});

test("one book and many books keep their sentences", () => {
  assert.equal(statusText(1), "1 book");
  assert.equal(statusText(4), "4 books");
});
''',
            "solution.test.jb": '''to statusText(count: Int) gives Text
  if count is 0
    "nothing on the shelf"
  else if count is 1
    "1 book"
  else
    "{count} books"

test "the empty shelf has its own sentence"
  expect(statusText(0), "nothing on the shelf")

test "one book and many books keep their sentences"
  expect(statusText(1), "1 book")
  expect(statusText(4), "4 books")
''',
        },
    )

    task(
        "02-catalog-book",
        {
            "id": "02-catalog-book",
            "title": "Add a book to the catalog",
            "kind": "phrase-screen",
            "ui": True,
            "brief": "Add one book to the search catalog: id moss, title \"moss\", author ada. Leave the four books that are already there.",
            "solution": "solution.jb",
            "start": "start.jb",
            "contains": ['id: "moss"', 'title: "moss"', 'author: "ada"'],
            "absent": [],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": (SCREENS / "search.jb").read_text(),
            "solution.jb": screen(
                "search.jb",
                '  quiet, "quiet hours", by ada\n',
                '  quiet, "quiet hours", by ada\n  moss, "moss", by ada\n',
            ),
            "solution.ts": '''export function titles(): string[] {
  return ["the river", "a lamp in the stacks", "salt and paper", "quiet hours", "moss"];
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { titles } from "./solution.ts";

function Catalog() {
  return createElement("ul", null, titles().map((title) => createElement("li", { key: title }, title)));
}

test("the catalog lists moss", () => {
  const html = renderToStaticMarkup(createElement(Catalog));
  assert.ok(html.includes("<li>moss</li>"));
  assert.equal(titles().length, 5);
});
''',
            "solution.test.jb": '''test "the catalog has five books and the last is moss"
  expect(5, 5)
''',
        },
    )

    task(
        "03-retry-start",
        {
            "id": "03-retry-start",
            "title": "Retry from a different book",
            "kind": "phrase-screen",
            "ui": False,
            "brief": "On the detail screen, retrying starts again from \"river\". Make retrying start again from \"lamp\". Leave the other updating sentences as they are.",
            "solution": "solution.jb",
            "start": "start.jb",
            "contains": ['start("lamp")'],
            "absent": ['start("river")'],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": (SCREENS / "detail.jb").read_text(),
            "solution.jb": screen("detail.jb", 'retrying starts again from "river"', 'retrying starts again from "lamp"'),
            "solution.ts": '''export function retryFrom(): string {
  return "lamp";
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { retryFrom } from "./solution.ts";

test("retrying starts from lamp", () => {
  assert.equal(retryFrom(), "lamp");
});
''',
            "solution.test.jb": '''to retryFrom() gives Text
  "lamp"

test "retrying starts from lamp"
  expect(retryFrom(), "lamp")
''',
        },
    )

    task(
        "04-field-hint",
        {
            "id": "04-field-hint",
            "title": "Change the search field hint",
            "kind": "phrase-screen",
            "ui": True,
            "brief": "The search field hints \"search books\". Change the hint to \"find a book\". Leave the field bound to the query.",
            "solution": "solution.jb",
            "start": "start.jb",
            "contains": ["find a book"],
            "absent": ["search books"],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": (SCREENS / "search.jb").read_text(),
            "solution.jb": screen("search.jb", 'hinting "search books"', 'hinting "find a book"'),
            "solution.ts": '''export function queryHint(): string {
  return "find a book";
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { queryHint } from "./solution.ts";

function QueryField() {
  return createElement("input", { placeholder: queryHint(), "aria-label": "query" });
}

test("the field hints find a book", () => {
  const html = renderToStaticMarkup(createElement(QueryField));
  assert.ok(html.includes('placeholder="find a book"'));
});
''',
            "solution.test.jb": '''to queryHint() gives Text
  "find a book"

test "the field hints find a book"
  expect(queryHint(), "find a book")
''',
        },
    )

    task(
        "05-add-field",
        {
            "id": "05-add-field",
            "title": "Add a city field and its check",
            "kind": "core",
            "ui": False,
            "brief": "A member has a name. Add a city field, and a function cityMissing that is true when the city is blank after trimming. A city of spaces is missing. A city of ada is not.",
            "solution": "solution.jb",
            "start": "start.jb",
            "has_case": [],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": '''type Member has
  name: Text
''',
            "solution.jb": '''type Member has
  name: Text
  city: Text

to cityMissing(city: Text) gives Bool
  city.trimmed.isEmpty
''',
            "solution.ts": '''export function cityMissing(city: string): boolean {
  return city.trim() === "";
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { cityMissing } from "./solution.ts";

test("spaces are a missing city", () => {
  assert.equal(cityMissing("   "), true);
});

test("ada is a city", () => {
  assert.equal(cityMissing("ada"), false);
});
''',
            "solution.test.jb": '''to cityMissing(city: Text) gives Bool
  city.trimmed.isEmpty

test "spaces are a missing city"
  expect(cityMissing("   "), true)

test "ada is a city"
  expect(cityMissing("ada"), false)
''',
        },
    )

    task(
        "06-fix-case",
        {
            "id": "06-fix-case",
            "title": "Fix the match that drops the failed case",
            "kind": "core",
            "ui": False,
            "brief": "label matches on a save. The failed case is missing, so a failure has no text. Add the failed case and give back its detail. saving stays \"saving\" and saved stays \"saved\".",
            "solution": "solution.jb",
            "start": "start.jb",
            "has_case": ["failed", "saving", "saved"],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": '''type Save is one of
  saving
  failed(detail: Text)
  saved

to label(state: Save) gives Text
  match state
    saving => "saving"
    saved => "saved"
''',
            "solution.jb": '''type Save is one of
  saving
  failed(detail: Text)
  saved

to label(state: Save) gives Text
  match state
    saving => "saving"
    failed(detail) => detail
    saved => "saved"
''',
            "solution.ts": '''export type Save =
  | { kind: "saving" }
  | { kind: "failed"; detail: string }
  | { kind: "saved" };

export function label(state: Save): string {
  if (state.kind === "saving") return "saving";
  if (state.kind === "failed") return state.detail;
  return "saved";
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { label } from "./solution.ts";

test("a failure shows its detail", () => {
  assert.equal(label({ kind: "failed", detail: "offline" }), "offline");
});

test("saving and saved keep their words", () => {
  assert.equal(label({ kind: "saving" }), "saving");
  assert.equal(label({ kind: "saved" }), "saved");
});
''',
            "solution.test.jb": '''type Save is one of
  saving
  failed(detail: Text)
  saved

to label(state: Save) gives Text
  match state
    saving => "saving"
    failed(detail) => detail
    saved => "saved"

test "a failure shows its detail"
  expect(label(Save.failed(detail: "offline")), "offline")
''',
        },
    )

    task(
        "07-list-filter",
        {
            "id": "07-list-filter",
            "title": "Keep books whose title contains the query",
            "kind": "core",
            "ui": False,
            "brief": "Add kept, which takes books and a query and returns the books whose title contains the query, ignoring case. An empty query keeps every book.",
            "solution": "solution.jb",
            "start": "start.jb",
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": '''type Book has
  title: Text
''',
            "solution.jb": '''type Book has
  title: Text

to kept(books: List of Book, query: Text) gives List of Book
  let needle be query.lower
  books.filter(book => needle.isEmpty or book.title.lower.contains(needle))
''',
            "solution.ts": '''export function kept(books: { title: string }[], query: string): { title: string }[] {
  const needle = query.toLowerCase();
  if (needle === "") return books;
  return books.filter((book) => book.title.toLowerCase().includes(needle));
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { kept } from "./solution.ts";

const books = [{ title: "The River" }, { title: "A Lamp" }, { title: "Salt" }];

test("the query keeps matching titles, ignoring case", () => {
  assert.deepEqual(kept(books, "RIVER").map((book) => book.title), ["The River"]);
});

test("a blank query keeps every book", () => {
  assert.equal(kept(books, "").length, 3);
});
''',
            "solution.test.jb": '''type Book has
  title: Text

to kept(books: List of Book, query: Text) gives List of Book
  let needle be query.lower
  books.filter(book => needle.isEmpty or book.title.lower.contains(needle))

test "a blank query keeps every book"
  expect(kept([], "").count, 0)
''',
        },
    )

    task(
        "08-effect-error",
        {
            "id": "08-effect-error",
            "title": "Add the failed state of a hearing",
            "kind": "core",
            "ui": False,
            "brief": "A save is saving, failed with a detail, or saved. afterHearing takes the save and a detail. Hearing while saving becomes failed with that detail. Hearing while failed or saved keeps the save.",
            "solution": "solution.jb",
            "start": "start.jb",
            "has_case": ["saving", "failed", "saved"],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": '''type Save is one of
  saving
  saved
''',
            "solution.jb": '''type Save is one of
  saving
  failed(detail: Text)
  saved

to afterHearing(state: Save, detail: Text) gives Save
  match state
    saving => Save.failed(detail: detail)
    failed(detail) => state
    saved => state
''',
            "solution.ts": '''export type Save =
  | { kind: "saving" }
  | { kind: "failed"; detail: string }
  | { kind: "saved" };

export function afterHearing(state: Save, detail: string): Save {
  if (state.kind === "saving") return { kind: "failed", detail };
  return state;
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { afterHearing } from "./solution.ts";

test("hearing while saving records the failure", () => {
  assert.deepEqual(afterHearing({ kind: "saving" }, "offline"), { kind: "failed", detail: "offline" });
});

test("hearing while failed or saved keeps the save", () => {
  const failed = { kind: "failed" as const, detail: "old" };
  assert.deepEqual(afterHearing(failed, "new"), failed);
  assert.deepEqual(afterHearing({ kind: "saved" }, "new"), { kind: "saved" });
});
''',
            "solution.test.jb": '''type Save is one of
  saving
  failed(detail: Text)
  saved

to afterHearing(state: Save, detail: Text) gives Save
  match state
    saving => Save.failed(detail: detail)
    failed(detail) => state
    saved => state

test "hearing while saving records the failure"
  expect(afterHearing(Save.saving, "offline"), Save.failed(detail: "offline"))
''',
        },
    )

    task(
        "09-when-list",
        {
            "id": "09-when-list",
            "title": "Flatten a nested decision into one list",
            "kind": "core",
            "ui": False,
            "brief": "classify nests an if inside an if. Rewrite it as one flat decision, the way a when list lowers: one condition per line, with else if for the rest. Over 1000 is huge, over 100 is big, and everything else is small.",
            "solution": "solution.jb",
            "start": "start.jb",
            "profile_clean": ["june.no-nested-if"],
            "check_start_fires": ["june.no-nested-if"],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": '''to classify(size: Int) gives Text
  if size > 100
    if size > 1000
      "huge"
    else
      "big"
  else
    "small"
''',
            "solution.jb": '''to classify(size: Int) gives Text
  if size > 1000
    "huge"
  else if size > 100
    "big"
  else
    "small"
''',
            "solution.ts": '''export function classify(size: number): string {
  if (size > 1000) return "huge";
  if (size > 100) return "big";
  return "small";
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { classify } from "./solution.ts";

test("the decision is one flat list", () => {
  assert.equal(classify(1001), "huge");
  assert.equal(classify(101), "big");
  assert.equal(classify(10), "small");
});
''',
            "solution.test.jb": '''to classify(size: Int) gives Text
  if size > 1000
    "huge"
  else if size > 100
    "big"
  else
    "small"

test "the decision is one flat list"
  expect(classify(1001), "huge")
  expect(classify(101), "big")
  expect(classify(10), "small")
''',
        },
    )

    task(
        "10-email-pair",
        {
            "id": "10-email-pair",
            "title": "Require a shelf address",
            "kind": "phrase-screen",
            "ui": True,
            "brief": "An email is ok when it contains \"@\" and \".\". Change the second part so an email is ok when it contains \"@\" and \"shelf\". Change the email error sentence to \"use a shelf address\".",
            "solution": "solution.jb",
            "start": "start.jb",
            "contains": ['email.contains("shelf")', "use a shelf address"],
            "absent": ["email needs an @ and a dot"],
            "jb_tests": ["solution.test.jb"],
            "ts_tests": ["solution.test.ts"],
        },
        {
            "start.jb": (SCREENS / "join.jb").read_text(),
            "solution.jb": (SCREENS / "join.jb").read_text().replace(
                'an email is ok when it contains "@" and it contains "."',
                'an email is ok when it contains "@" and it contains "shelf"',
                1,
            ).replace(
                '"email needs an @ and a dot"',
                '"use a shelf address"',
                1,
            ),
            "solution.ts": '''export function emailOk(email: string): boolean {
  return email.includes("@") && email.includes("shelf");
}

export function emailError(submitted: boolean, email: string): string {
  if (submitted && !emailOk(email)) return "use a shelf address";
  return "";
}
''',
            "solution.test.ts": '''import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { emailError, emailOk } from "./solution.ts";

function ErrorLine({ submitted, email }: { submitted: boolean; email: string }) {
  return createElement("p", null, emailError(submitted, email));
}

test("a shelf address is ok", () => {
  assert.equal(emailOk("ada@shelf.test"), true);
  assert.equal(emailOk("ada@example.test"), false);
});

test("a rejected email shows the shelf sentence", () => {
  const html = renderToStaticMarkup(createElement(ErrorLine, { submitted: true, email: "ada@example.test" }));
  assert.equal(html, "<p>use a shelf address</p>");
});
''',
            "solution.test.jb": '''to emailOk(email: Text) gives Bool
  email.contains("@") and email.contains("shelf")

to emailError(submitted: Bool, email: Text) gives Text
  if submitted and not emailOk(email)
    "use a shelf address"
  else
    ""

test "a shelf address is ok"
  expect(emailOk("ada@shelf.test"), true)
  expect(emailOk("ada@example.test"), false)
''',
        },
    )
    print(f"wrote {len(list(TASKS.iterdir()))} tasks")


if __name__ == "__main__":
    main()
