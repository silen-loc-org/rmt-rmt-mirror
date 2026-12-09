import java.util.concurrent.ConcurrentHashMap

fun add(a: Int, b: Int): Int = a + b

fun mergeSum(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 1)
    return m.merge("k", 1, Integer::sum)
}

fun mergeAdd(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 1)
    return m.merge("k", 1, ::add)
}

fun main() {
    println(mergeSum())
    println(mergeAdd())
}
