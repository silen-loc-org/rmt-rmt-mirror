class Node {
    val children = sortedMapOf<String, Node>(String.CASE_INSENSITIVE_ORDER)

    fun at(segments: List<String>): Node =
        if (segments.isEmpty()) {
            this
        } else {
            children.getOrPut(segments.first()) { Node() }.at(segments.drop(1))
        }

    fun at2(key: String): Node = children.getOrPut(key) { Node() }

    fun lines(depth: Int): List<String> =
        children.flatMap { (segment, child) ->
            listOf(segment + depth) +
                child.lines(depth + 1)
        }
}

fun main() {
    println(Node().at(listOf("a", "b")).lines(0))
}
