// Mixed value types of a generic call (row 15r44a1a7a3c): the type variable takes the common supertype of
// every argument, so a read of the other type runs without a ClassCastException.
fun <K, V> mk(vararg p: Pair<K, V>): Map<K, V> = mapOf(*p)

fun <T> pick(a: T, b: T): T = a

fun main() {
    val m = mapOf("a" to 1, "b" to "x")
    val v = m["b"]
    println(v)
    println(m["a"])
    for ((k, value) in m) println("$k=$value")
    println(m.values.first())
    val mm = mutableMapOf("a" to 1, "b" to "x")
    println(mm["b"])
    val hm = hashMapOf("a" to 1, "b" to "x")
    println(hm["b"])
    val u = mapOf(1 to "a", "b" to 2)
    val w = u["b"]
    println(if (w is String) "str" else "other")
    println(w)
    println(u.values.toList())
    println(mk(1 to "a", "b" to 2)["b"])
    val s = setOf(1, "a")
    println(s.first())
    println(s.elementAt(1))
    val nested = listOf(listOf(1), listOf("a"))
    println(nested[1][0])
    println(pick(1, "x"))
    val pairs = listOf(Pair("a", 1), Pair("b", "x"))
    println(pairs[1].second)
    println(listOf(1 to "a", 2 to 3)[1].second)
    val elements = listOf(1, "two", 3.0)
    println(elements[1])
}
