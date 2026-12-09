// Row 15u34f: a `when` over a Long with constant conditions (`1L, 2L ->`), statement and value.
fun f(x: Long): String = when (x) {
    1L, 2L -> "small"
    3L -> "three"
    else -> "other"
}

fun g(x: Long): Int {
    when (x) {
        10L -> println("ten")
        20L, 30L -> println("twenty or thirty")
    }
    return 0
}

fun main() {
    println(f(2L))
    println(f(9L))
    println(g(20L) + g(5L))
    println(f(3L) + g(10L))
}
