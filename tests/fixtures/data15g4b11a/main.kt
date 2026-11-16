data class Weighted<T>(val range: T, val priority: Double) {
    val contentType get() = range // backward compatibility
}

fun main() {
    val w = Weighted("a", 1.5)
    println(w.contentType)
    println(w)
    println(w.copy(priority = 2.0))
}
