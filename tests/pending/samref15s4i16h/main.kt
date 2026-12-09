import java.util.concurrent.ConcurrentHashMap

fun add(a: Int, b: Int): Int = a + b

fun mergeLocal(): Int? {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", 1)
    val f: (Int, Int) -> Int = ::add
    return m.merge("k", 1, f)
}

fun main() {
    println(mergeLocal())
}
