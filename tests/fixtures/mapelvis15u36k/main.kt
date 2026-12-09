// An elvis of a `get` of a `LinkedHashMap<V, Int>` (a Java member returning `V`, read as `Int!`) with a primitive right
// side, in a generic function: the wrapper is kept for the null test, then unboxed.
fun <K, V : Any> countBy(xs: List<K>, f: (K) -> V): Map<V, Int> {
    val m = LinkedHashMap<V, Int>()
    for (x in xs) {
        val k = f(x)
        m[k] = (m[k] ?: 0) + 1
    }
    return m
}

fun <V : Any> cnt(k: V): Int {
    val m = LinkedHashMap<V, Int>()
    val r = m[k] ?: 0
    return r
}

fun main() {
    println(countBy(listOf(1, 2, 3, 4, 5)) { it % 2 == 0 })
    println(cnt("a"))
}
