fun find(name: String): String? = if (name == "x") name else null

fun main() {
    val base = find("pancake") ?: error("missing")
    println(listOf(1, 2).map { it + 1 })
}
