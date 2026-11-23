class PL(val items: List<String>)

inline fun PL.preferred(offered: List<String>, pick: (String) -> Boolean): String? {
    items.forEach { if (pick(it)) return it }
    return null
}

fun main() {
    val pl = PL(listOf("a", "b"))
    println(pl.preferred(listOf("x")) { it == "b" })
}
