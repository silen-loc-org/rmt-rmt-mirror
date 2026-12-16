fun probe(s: Long): Long {
    val m = java.util.HashMap<Int, Long>()
    m.also { it.put(1, s) }
    return s + m.size
}

fun probeInt(s: Int): Int {
    val m = java.util.HashMap<Int, Int>()
    m.also { it.put(2, s) }
    return s + m.size
}

fun main() {
    println(probe(5L))
    println(probeInt(7))
    val n = java.util.HashMap<String, Long>()
    n.also { it.put("a", 3L) }.also { it.put("b", 4L) }
    println(n.size)
}
