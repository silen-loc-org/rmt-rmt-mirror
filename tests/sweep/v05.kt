fun <K, V> invert(m: Map<K, V>): Map<V, K> = m.entries.associate { (k, v) -> v to k }
fun main() { println(invert(mapOf(1 to "a", 2 to "b"))) }
