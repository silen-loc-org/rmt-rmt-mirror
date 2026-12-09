import java.util.HashMap
import java.util.concurrent.ConcurrentHashMap

fun hashForEach() {
    val m = HashMap<String, Int>()
    m.forEach { k, v -> println(v) }
}

fun cmMerge() {
    val m = ConcurrentHashMap<String, Int>()
    m.merge("k", 1) { a, b -> a + b }
}

fun main() {
    hashForEach()
    cmMerge()
}
