class PL(val items: List<String>)

inline fun PL.preferred(pick: (String) -> Boolean): String? {
    for (item in items) {
        if (pick(item)) return item
    }
    return null
}

fun main() {
    val pl = PL(listOf("a", "b"))
    println(pl.preferred { it == "b" })
}
