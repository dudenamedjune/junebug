package shelf

sealed interface Node {
    data class Text(val value: String, val role: String) : Node
    data class Stack(val axis: String, val children: List<Node>) : Node
    data class Row(val key: String, val title: String, val subtitle: String)
    data class ListRows(val rows: List<Row>) : Node
    data class Button(val label: String, val enabled: Boolean) : Node
    data class Field(val field: String, val value: String, val hint: String) : Node
    data class Picture(val source: String, val description: String) : Node
    data class Gap(val size: Int) : Node
    data class Scrolling(val child: Node) : Node
    data class Waiting(val text: String) : Node
    data class Switch(val field: String, val value: Boolean, val label: String) : Node
    data class Link(val label: String) : Node
    data object Rule : Node
}
