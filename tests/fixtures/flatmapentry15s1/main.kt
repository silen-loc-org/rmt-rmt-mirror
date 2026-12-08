class Node {
    val children = mutableMapOf<String, Node>()

    fun lines(depth: Int): List<String> =
        children.flatMap { (segment, child) ->
            listOf(segment + depth) +
                child.lines(depth + 1)
        }
}

fun main() {
    println(Node().lines(0))
}
