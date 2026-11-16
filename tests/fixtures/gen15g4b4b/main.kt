class Weighted<T>(val range: T, val priority: Double) {
    val contentType get() = range
}

fun main() {
    val w = Weighted("a", 1.5)
    println(w.contentType)
    println(w.priority)
}
