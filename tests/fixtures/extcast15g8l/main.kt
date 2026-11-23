class PL(val items: List<String>)

inline fun PL.first2(pick: (String) -> Boolean): String = if (pick(items[0])) items[0] else items[1]

fun main() {
    val pl = PL(listOf("a", "b"))
    println(pl.first2 { it == "b" })
}
