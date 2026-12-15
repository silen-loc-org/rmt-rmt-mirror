class P(val name: String)

fun main() {
    val m = listOf(3, 1).minByOrNull { it }
    val v = mapOf("a" to listOf(P("z"), P("b")))
    val r = v.mapValues { (_, l) -> l.sortedBy { it.name } }
    println(m)
    println(r.size)
}
