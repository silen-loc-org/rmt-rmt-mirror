class P(val name: String)

fun pick(xs: List<P>): List<String> = xs.sortedBy { it.name }.map { it.name }

fun main() {
    val m = listOf(3, 1).minByOrNull { it }
    val v = mapOf("a" to listOf(P("z"), P("b")), "c" to listOf(P("y"), P("a"), P("m")))
    val r = v.mapValues { (_, l) -> l.sortedBy { it.name } }
    println(m)
    println(r.size)
    for ((k, l) in r) println("$k ${l.map { it.name }}")
    println(pick(listOf(P("q"), P("e"))))
    println(listOf("b", "A").sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it }))
}
