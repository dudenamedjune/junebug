import androidx.compose.foundation.layout.Column
import androidx.compose.ui.Modifier
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

private data class Book(val title: String, val author: String, val summary: String)

@Composable
fun DetailScreen(bookId: String, load: suspend (String) -> String) {
    var status by remember { mutableStateOf("loading") }
    var error by remember { mutableStateOf("") }
    var book by remember { mutableStateOf<Book?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    LaunchedEffect(bookId, attempt) {
        status = "loading"
        try {
            val parts = load(bookId).split("|")
            book = Book(parts[0], parts[1], parts[2])
            status = "ready"
        } catch (reason: Exception) {
            error = reason.message ?: "not found"
            status = "failed"
        }
    }
    when (status) {
        "loading" -> {
            CircularProgressIndicator()
            Text("loading the book")
        }
        "failed" -> Column {
            Text("could not load the book")
            Text(error)
            Button(onClick = { attempt += 1 }) { Text("retry") }
        }
        else -> Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(book?.title ?: "")
            Text(book?.author ?: "")
            HorizontalDivider()
            Text(book?.summary ?: "")
        }
    }
}
