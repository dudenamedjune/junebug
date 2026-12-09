import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

private data class Book(val id: String, val title: String, val author: String)

private val catalog = listOf(
    Book("river", "the river", "june"),
    Book("lamp", "a lamp in the stacks", "sam"),
    Book("salt", "salt and paper", "june"),
    Book("quiet", "quiet hours", "ada"),
)

@Composable
fun SearchScreen() {
    var query by remember { mutableStateOf("") }
    var selected by remember { mutableStateOf("") }
    val needle = query.trim().lowercase()
    val found = catalog.filter { needle.isEmpty() || needle in it.title.lowercase() || needle in it.author.lowercase() }
    val status = when (found.size) {
        0 -> "no books match"
        1 -> "1 book"
        else -> "${found.size} books"
    }
    Column {
        Text("shelf")
        OutlinedTextField(query, { query = it }, label = { Text("search books") })
        Text(status)
        val chosen = catalog.find { it.id == selected }
        if (chosen != null) Text("selected: ${chosen.title}")
        LazyColumn {
            items(found, key = { it.id }) { book ->
                Button(onClick = { selected = book.id }) { Text(book.title) }
                Text(book.author)
            }
        }
    }
}
