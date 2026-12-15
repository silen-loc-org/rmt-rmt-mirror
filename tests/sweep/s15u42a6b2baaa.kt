class M : AbstractMap<String, Int>() {
    override val entries: Set<Map.Entry<String, Int>> get() = setOf(java.util.AbstractMap.SimpleEntry("a", 1))
}

class H : java.util.HashMap<String, Int>()

fun probe(m: M): Int = m.getOrDefault("b", 7)

fun main() {
    val m = M()
    println(m.getOrDefault("b", 7))
    println(probe(m))
    println(m.getOrDefault("a", 7) + 1)
    println(m.get("a"))
    println(m["a"])
    println(m.containsKey("a"))
    println(m.size)
    val h = H()
    h["x"] = 5
    println(h.getOrDefault("x", 0))
    println(h.getOrDefault("y", 9))
}
