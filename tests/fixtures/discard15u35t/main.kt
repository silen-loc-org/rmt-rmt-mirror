// A discarded inline call's value (`map`) is popped with no line of its own, as kotlinc writes it.
fun discarded(): String {
    listOf(3, 4).map { it + 1 }
    return "miss"
}

class Tree(val label: String) {
    fun walk(depth: Int): String = buildString {
        this@Tree.label.let { append(it) }
        append(":" + depth)
    }
}

fun main() {
    println(discarded())
    println(Tree("a").walk(2))
}
