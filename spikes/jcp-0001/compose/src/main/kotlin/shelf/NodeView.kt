package shelf

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun NodeView(
    node: Node,
    onTyping: (String, String) -> Unit,
    onSwitching: (String, Boolean) -> Unit,
    onPressing: (String) -> Unit,
) {
    when (node) {
        is Node.Text -> if (node.value.isNotEmpty()) Text(node.value)
        is Node.Stack -> {
            if (node.axis == "beside") {
                Row { node.children.forEach { NodeView(it, onTyping, onSwitching, onPressing) } }
            } else {
                Column { node.children.forEach { NodeView(it, onTyping, onSwitching, onPressing) } }
            }
        }
        is Node.ListRows -> Column {
            node.rows.forEach { row ->
                Button(onClick = { onPressing(row.key) }) { Text(row.title) }
                Text(row.subtitle)
            }
        }
        is Node.Button -> Button(onClick = { onPressing(node.label) }, enabled = node.enabled) { Text(node.label) }
        is Node.Field -> OutlinedTextField(
            value = node.value,
            onValueChange = { onTyping(node.field, it) },
            label = { Text(node.hint) },
        )
        is Node.Picture -> Text(node.description)
        is Node.Gap -> Spacer(Modifier.height(node.size.dp))
        is Node.Scrolling -> Column(Modifier.verticalScroll(rememberScrollState())) {
            NodeView(node.child, onTyping, onSwitching, onPressing)
        }
        is Node.Waiting -> Column {
            CircularProgressIndicator()
            Text(node.text)
        }
        is Node.Switch -> Row(Modifier.padding(0.dp)) {
            Checkbox(checked = node.value, onCheckedChange = { onSwitching(node.field, it) })
            Text(node.label)
        }
        is Node.Link -> TextButton(onClick = { onPressing(node.label) }) { Text(node.label) }
        Node.Rule -> HorizontalDivider()
    }
}
