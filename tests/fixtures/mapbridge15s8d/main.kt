class M : LinkedHashMap<String, Int>() {
    override fun removeEldestEntry(e: MutableMap.MutableEntry<String, Int>?) = size > 3
}

class H : HashMap<Pair<String, Int>, String>()

fun anon(): LinkedHashMap<String, Int> = object : LinkedHashMap<String, Int>() {
    override fun removeEldestEntry(e: MutableMap.MutableEntry<String, Int>?) = size > 3
}

fun main() {
    val m = M()
    m["a"] = 1
    println(m.size)
    println(anon().size)
    println(H().size)
}
