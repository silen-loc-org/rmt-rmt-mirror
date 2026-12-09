import java.util.concurrent.ConcurrentHashMap

fun mergePlus(): Int? {
    val m = mutableMapOf("x" to 1)
    return m.merge("x", 5, Int::plus)
}

fun mergeTimes(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 2)
    return m.merge("k", 3, Int::times)
}

fun mergeCompare(): Int? {
    val m = mutableMapOf("x" to 1)
    return m.merge("x", 5, Int::compareTo)
}

fun mergeStr(): String? {
    val m = mutableMapOf("x" to "a")
    return m.merge("x", "b", String::plus)
}

fun main() {
    println(mergePlus())
    println(mergeTimes())
    println(mergeCompare())
    println(mergeStr())
}
