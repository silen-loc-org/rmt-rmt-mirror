import java.util.concurrent.ConcurrentHashMap

fun mergeSum(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 1)
    m.merge("k", 41, Integer::sum)
    return m.merge("k", 1, Integer::sum)
}

fun mergeMax(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("a", 7)
    return m.merge("a", 3, Integer::max)
}

fun main() {
    println(mergeSum())
    println(mergeMax())
    val list = mutableListOf("", "a", "")
    list.removeIf(String::isEmpty)
    println(list)
}
