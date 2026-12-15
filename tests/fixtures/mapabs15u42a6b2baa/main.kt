class M : AbstractMap<String, Int>() {
    override val entries: Set<Map.Entry<String, Int>> get() = setOf(java.util.AbstractMap.SimpleEntry("a", 1))
}

fun main() {
    val m = M()
    println(m.containsKey("a"))
    println(m.containsValue(1))
    println(m.get("a"))
    println(m.size)
}
