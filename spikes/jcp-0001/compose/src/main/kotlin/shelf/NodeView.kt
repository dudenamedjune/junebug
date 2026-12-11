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
    onEdit: (String, String) -> Unit,
    onToggle: (String, Boolean) -> Unit,
    onPress: (String) -> Unit,
) {
    when (node) {
        is Node.Text -> if (node.value.isNotEmpty()) Text(node.value)
        is Node.Stack -> {
            if (node.axis == "across") {
                Row { node.children.forEach { NodeView(it, onEdit, onToggle, onPress) } }
            } else {
                Column { node.children.forEach { NodeView(it, onEdit, onToggle, onPress) } }
            }
        }
        is Node.ListRows -> Column {
            node.rows.forEach { row ->
                Button(onClick = { onPress(row.key) }) { Text(row.title) }
                Text(row.subtitle)
            }
        }
        is Node.Button -> Button(onClick = { onPress(node.label) }, enabled = node.enabled) { Text(node.label) }
        is Node.Input -> OutlinedTextField(
            value = node.value,
            onValueChange = { onEdit(node.field, it) },
            label = { Text(node.placeholder) },
        )
        is Node.Image -> Text(node.description)
        is Node.Space -> Spacer(Modifier.height(node.size.dp))
        is Node.Scroll -> Column(Modifier.verticalScroll(rememberScrollState())) {
            NodeView(node.child, onEdit, onToggle, onPress)
        }
        is Node.Busy -> Column {
            CircularProgressIndicator()
            Text(node.caption)
        }
        is Node.Toggle -> Row(Modifier.padding(0.dp)) {
            Checkbox(checked = node.value, onCheckedChange = { onToggle(node.field, it) })
            Text(node.label)
        }
        is Node.Link -> TextButton(onClick = { onPress(node.label) }) { Text(node.label) }
        Node.Divider -> HorizontalDivider()
    }
}
