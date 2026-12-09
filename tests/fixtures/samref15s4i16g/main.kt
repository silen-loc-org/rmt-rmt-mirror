import java.util.concurrent.ConcurrentHashMap

fun mergeSum(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 1)
    return m.merge("k", 1, Integer::sum)
}

fun main() {
    println(mergeSum())
}
