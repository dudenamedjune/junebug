"""Language-neutral task descriptions for the three sample screens.

The same English is used for junebug, JSX useState, and JSX same-behavior.
It names the data and the behavior. It does not use junebug keywords.
"""

BRIEFS = {
    "search": """A shelf search screen.
The state is a query string and a selected id. Both start empty.
The catalog is four books: id river titled "the river" by june, lamp titled "a lamp in the stacks" by sam, salt titled "salt and paper" by june, quiet titled "quiet hours" by ada.
The found books, ignoring case, are the catalog books whose title or author contains the query, or every book when the query is blank.
The status line is "no books match" when none are found, "1 book" when one is found, and "{the count} books" otherwise.
The title of an id is that book's title, or the id itself when there is no such book.
The selected line is empty when nothing is selected, otherwise "selected: {the title of the selected}".
Opening a book selects it.
The screen is titled "shelf". It has a field for the query with the hint "search books". Typing in the field sets the query. The status line is shown in small text beside the selected line. A scrolling list shows each found book as a row of title then author. Tapping a row opens that book.
""",
    "join": """A join form. Submitting records the attempt. It does not throw.
The state is name, email, news, and submitted. Name and email start empty, news starts off, submitted starts no.
An email is ok when it contains "@" and it contains ".".
The name error is "name is required" when it was submitted and the name is blank.
The email error is "email needs an @ and a dot" when it was submitted and the email is not ok.
The join is accepted when it was submitted and the name is not blank and the email is ok.
The news line is "we will write to you" when news is on, otherwise "we will not write to you".
Submitting records the current values.
When the join is accepted, the screen title is "you are on the list" and it shows the name and the news line in small text.
Otherwise the title is "join the shelf". It has a field for the name hinting "your name", a field for the email hinting "you@example.com", the name error, the email error, a switch for the news labeled "write to me", the news line in small text, and a button "join" that submits.
""",
    "detail": """A book detail screen. Loading and failure are state. The fetch is an effect.
A status is loading, failed with a detail, or ready.
The state is book id, title, author, summary, and status.
A reply is a book. Actions are retrying, going back, and hearing a receipt.
A detail starts from a book id with that id, empty title, author, and summary, and status loading.
While the status is loading, the request is get "shelf:/books/{the book id}".
The piece of a body at an index is the body split on "|", at that index, or else "".
A loaded book keeps the book id and fills title, author, and summary from the body in that order, and the status is ready.
The cover is "shelf:/books/{the book id}/cover".
Updating: retrying starts again from "river"; when the book arrives, show it; when loading fails, show the reason; anything else keeps the current state.
While loading, the screen waits on "loading the book".
When failed, the title is "could not load", the detail is shown, and a button "try again" retries.
When ready, the title is the book title, the cover image is shown, then the author, then the summary, and a button "back" goes back.
""",
}

LANG = {
    "junebug": "junebug phrase form",
    "jsx-usestate": "React JSX, one function component, useState for the state",
    "jsx-same-behavior": "TypeScript React. Keep each state transition in a named function. The component holds one state value",
}


def writing_prefix(screen, form):
    return (
        f"Write this screen. Output only the program, in {LANG[form]}.\n\n"
        f"{BRIEFS[screen].strip()}\n\n"
        "Program:\n"
    )
