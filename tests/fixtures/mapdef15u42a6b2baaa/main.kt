class M : AbstractMap<String, Int>() {
    override val entries: Set<Map.Entry<String, Int>> get() = setOf(java.util.AbstractMap.SimpleEntry("a", 1))
}

fun probe(m: M): Int = m.getOrDefault("b", 7)

fun main() {
    val m = M()
    println(m.getOrDefault("b", 7))
    println(probe(m))
    println(m.get("a"))
    println(m["a"])
    println(m.containsKey("a"))
    println(m.size)
}
