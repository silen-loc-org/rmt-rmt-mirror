class PL(val items: List<String>)

fun preferred(pl: PL, pick: (String) -> Boolean): String? {
    pl.items.forEach { if (pick(it)) return it }
    return null
}

fun main() {
    val pl = PL(listOf("a", "b"))
    println(preferred(pl) { it == "b" })
}
