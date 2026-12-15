fun find(name: String): String? = if (name == "x") name else null

fun main() {
    val base = find("pancake") ?: error("missing")
    println(base)
    println(listOf(1, 2).map { it + 1 })
    println(listOf(3, 4).filter { it > 3 })
}
