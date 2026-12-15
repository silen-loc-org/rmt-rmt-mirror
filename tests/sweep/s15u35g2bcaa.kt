class P(val name: String)

fun main() {
    val m = listOf(3, 1).minByOrNull { it }
    val v = mapOf("a" to listOf(P("z"), P("b")), "c" to listOf(P("q")))
    val r = v.mapValues { (_, l) -> l.sortedBy { it.name } }
    println(m)
    println(r.keys)
    println(r.values.map { l -> l.map { it.name } })
    println(listOf("xyz", "ab").minByOrNull { it.length })
}
