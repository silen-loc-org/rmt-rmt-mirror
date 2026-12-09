// Generic functions returning primitives: Number bounds, lambdas over T, Comparable clamp, Map<V, Int> results.
fun <T : Number> twiceD(x: T): Double = x.toDouble() * 2
fun <T : Number> asInt(x: T): Int = x.toInt() + 1
fun <T> identityLen(x: T, f: (T) -> Int): Int = f(x) * 10
fun <T : Comparable<T>> clampTo(x: T, lo: T, hi: T): T = if (x < lo) lo else if (x > hi) hi else x

fun <T> pickFirst(xs: List<T>, p: (T) -> Boolean): T? {
    for (x in xs) if (p(x)) return x
    return null
}

fun <K, V : Any> countBy(xs: List<K>, f: (K) -> V): Map<V, Int> {
    val m = LinkedHashMap<V, Int>()
    for (x in xs) {
        val k = f(x)
        m[k] = (m[k] ?: 0) + 1
    }
    return m
}

fun main() {
    println(twiceD(3))
    println(twiceD(2.5f))
    println(twiceD(7L))
    println(asInt(3.9))
    println(asInt(10L))
    println(identityLen("abc") { it.length })
    println(identityLen(4) { it + 1 })
    println(clampTo(15, 0, 10))
    println(clampTo(-3L, -1L, 5L))
    println(clampTo("m", "a", "k"))
    val first = pickFirst(listOf(1, 4, 9)) { it > 3 }
    println(first?.plus(1))
    println(pickFirst(listOf(1.0, 2.0)) { it > 5 })
    println(countBy(listOf(1, 2, 3, 4, 5)) { it % 2 == 0 })
    println(twiceD(asInt(1L)) + clampTo(2.5, 0.0, 1.0))
}
