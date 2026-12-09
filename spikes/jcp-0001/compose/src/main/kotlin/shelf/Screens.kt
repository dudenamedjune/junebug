package shelf

data class Join(val name: String, val email: String, val news: Boolean, val submitted: Boolean)

fun startJoin() = Join("", "", false, false)

private fun emailOk(email: String) = email.contains("@") && email.contains(".")

fun updateJoin(state: Join, kind: String, field: String = "", value: String = "", flag: Boolean = false): Join = when (kind) {
    "typing" -> when (field) {
        "name" -> state.copy(name = value)
        "email" -> state.copy(email = value)
        else -> state
    }
    "switching" -> if (field == "news") state.copy(news = flag) else state
    "submitting" -> state.copy(submitted = true)
    else -> state
}

fun viewJoin(state: Join): Node {
    val accepted = state.submitted && state.name.trim().isNotEmpty() && emailOk(state.email)
    if (accepted) {
        val news = if (state.news) "we will write to you" else "we will not write to you"
        return Node.Stack("down", listOf(
            Node.Text("you are on the list", "title"),
            Node.Text(state.name, "body"),
            Node.Text(news, "smallPrint"),
        ))
    }
    val nameError = if (state.submitted && state.name.trim().isEmpty()) "name is required" else ""
    val emailError = if (state.submitted && !emailOk(state.email)) "email needs an @ and a dot" else ""
    return Node.Stack("down", listOf(
        Node.Text("join the shelf", "title"),
        Node.Text("name", "label"),
        Node.Field("name", state.name, "ada lovelace"),
        Node.Text(nameError, "error"),
        Node.Text("email", "label"),
        Node.Field("email", state.email, "ada@shelf.test"),
        Node.Text(emailError, "error"),
        Node.Switch("news", state.news, "write to me"),
        Node.Gap(8),
        Node.Button("join", true),
    ))
}

data class Book(val id: String, val title: String, val author: String)

private val catalog = listOf(
    Book("river", "the river", "june"),
    Book("lamp", "a lamp in the stacks", "sam"),
    Book("salt", "salt and paper", "june"),
    Book("quiet", "quiet hours", "ada"),
)

data class Search(val query: String, val selected: String)

fun startSearch() = Search("", "")

fun viewSearch(state: Search): Node {
    val needle = state.query.trim().lowercase()
    val found = catalog.filter { needle.isEmpty() || needle in it.title.lowercase() || needle in it.author.lowercase() }
    val status = when (found.size) {
        0 -> "no books match"
        1 -> "1 book"
        else -> "${found.size} books"
    }
    val selected = if (state.selected.isEmpty()) "" else "selected: ${catalog.find { it.id == state.selected }?.title ?: state.selected}"
    return Node.Stack("down", listOf(
        Node.Text("shelf", "title"),
        Node.Field("query", state.query, "search books"),
        Node.Stack("beside", listOf(Node.Text(status, "smallPrint"), Node.Text(selected, "body"))),
        Node.Scrolling(Node.ListRows(found.map { Node.Row(it.id, it.title, it.author) })),
    ))
}

data class Detail(val bookId: String, val title: String, val author: String, val summary: String, val status: String, val error: String)

fun startDetail(bookId: String) = Detail(bookId, "", "", "", "loading", "")

fun requestUrl(state: Detail): String? = if (state.status == "loading") "shelf:/books/${state.bookId}" else null

fun viewDetail(state: Detail): Node = when (state.status) {
    "loading" -> Node.Stack("down", listOf(Node.Waiting("loading"), Node.Text("loading the book", "smallPrint")))
    "failed" -> Node.Stack("down", listOf(
        Node.Text("could not load the book", "title"),
        Node.Text(state.error, "error"),
        Node.Button("retry", true),
    ))
    else -> Node.Scrolling(Node.Stack("down", listOf(
        Node.Picture("shelf:/books/${state.bookId}/cover", state.title),
        Node.Text(state.title, "title"),
        Node.Text(state.author, "body"),
        Node.Rule,
        Node.Text(state.summary, "body"),
        Node.Link("back to the shelf"),
    )))
}
