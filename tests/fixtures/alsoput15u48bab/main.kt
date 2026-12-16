fun probe(s: Long): Long {
    val m = java.util.HashMap<Int, Long>()
    m.also { it.put(1, s) }
    return s
}

fun main() {
    println(probe(5L))
}
