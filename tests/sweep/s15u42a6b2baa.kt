class M : AbstractMap<String, Int>() {
    override val entries: Set<Map.Entry<String, Int>> get() = setOf(java.util.AbstractMap.SimpleEntry("a", 1))
}

class N : AbstractMap<String, Long>() {
    override val entries: Set<Map.Entry<String, Long>> get() = setOf(java.util.AbstractMap.SimpleEntry("k", 9L))
}

fun main() {
    val m = M()
    println(m.containsKey("a"))
    println(m.containsKey("z"))
    println(m.containsValue(1))
    println(m.containsValue(2))
    println(m.get("a"))
    println(m.get("q"))
    println(m.getOrDefault("b", 7))
    println(m.getOrDefault("a", 7))
    println(m.size)
    val n = N()
    println(n.containsValue(9L))
    println(n.getOrDefault("k", 3L))
    println(n.getOrDefault("x", 3L))
}
