import java.util.concurrent.ConcurrentHashMap

fun main() {
    val m = mutableMapOf("x" to 1)
    m.merge("x", 5, Int::plus)
    m.putIfAbsent("y", 2)
    println(m)
    val c = ConcurrentHashMap<String, Int>()
    c.put("k", 4)
    println(c.merge("k", 3, Int::times))
    println(c.merge("k", 9, Int::compareTo))
    val s = mutableMapOf("a" to "b")
    println(s.merge("a", "c", String::plus))
}
