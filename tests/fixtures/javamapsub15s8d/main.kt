class Lru(private val max: Int) : LinkedHashMap<Pair<String, Int>, String>(16, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Pair<String, Int>, String>): Boolean =
        size > max
}

class Plain : HashMap<String, Long>()

fun main() {
    val lru = Lru(2)
    lru.put("a" to 1, "x")
    lru.put("b" to 2, "y")
    lru.put("c" to 3, "z")
    println(lru.size)
    val plain = Plain()
    plain.putAll(mapOf("k" to 4L))
    println(plain.get("k"))
}
