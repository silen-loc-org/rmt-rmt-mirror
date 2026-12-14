@JvmInline
value class Key(val s: String)

@JvmInline
value class Qty(val n: Int)

fun <K, V> pairs(ks: List<K>, vs: List<V>): Map<K, V> = buildMap {
    for (i in ks.indices) put(ks[i], vs[i])
}

fun main() {
    val m = buildMap<Key, Qty> {
        put(Key("a"), Qty(1))
        put(Key("b"), Qty(2))
    }
    println(m)
    println(pairs(listOf(Key("x")), listOf(Qty(3))))
    val n = buildMap { put(Key("z"), Qty(4)) }
    println(n)
}
