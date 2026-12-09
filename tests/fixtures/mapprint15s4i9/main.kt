import java.util.concurrent.ConcurrentHashMap

fun cmMerge() {
    val m = ConcurrentHashMap<String, Int>()
    println(m.merge("k", 1) { a, b -> a + b })
}

fun main() {
    cmMerge()
}
