package shelf

sealed interface Node {
    data class Text(val value: String, val role: String) : Node
    data class Stack(val axis: String, val children: List<Node>) : Node
    data class Row(val key: String, val title: String, val subtitle: String)
    data class ListRows(val rows: List<Row>) : Node
    data class Button(val label: String, val enabled: Boolean) : Node
    data class Input(val field: String, val value: String, val placeholder: String) : Node
    data class Image(val source: String, val description: String) : Node
    data class Space(val size: Int) : Node
    data class Scroll(val child: Node) : Node
    data class Busy(val caption: String) : Node
    data class Toggle(val field: String, val value: Boolean, val label: String) : Node
    data class Link(val label: String) : Node
    data object Divider : Node
}
