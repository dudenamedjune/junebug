import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

@Composable
fun JoinScreen() {
    var name by remember { mutableStateOf("") }
    var email by remember { mutableStateOf("") }
    var news by remember { mutableStateOf(false) }
    var submitted by remember { mutableStateOf(false) }
    val emailOk = "@" in email && "." in email
    val accepted = submitted && name.trim().isNotEmpty() && emailOk
    if (accepted) {
        Column {
            Text("you are on the list")
            Text(name)
            Text(if (news) "we will write to you" else "we will not write to you")
        }
    } else {
        Column {
            Text("join the shelf")
            OutlinedTextField(name, { name = it }, label = { Text("name") })
            if (submitted && name.trim().isEmpty()) Text("name is required")
            OutlinedTextField(email, { email = it }, label = { Text("email") })
            if (submitted && !emailOk) Text("email needs an @ and a dot")
            Checkbox(news, { news = it })
            Text("write to me")
            Button(onClick = { submitted = true }) { Text("join") }
        }
    }
}
