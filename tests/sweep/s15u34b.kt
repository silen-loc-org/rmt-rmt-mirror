// Row 15u34b: a `when` range over a Long whose bound is -1 (`in 1L..-1L`, kotlinc's `x < 0`) or Long.MAX_VALUE
// (`in 0L..Long.MAX_VALUE`, no `bound + 1`).
fun empty(x: Long): String = when (x) {
    in 1L..-1L -> "empty"
    else -> "other"
}

fun positive(x: Long): String = when (x) {
    in 0L..Long.MAX_VALUE -> "pos"
    else -> "neg"
}

fun main() {
    println(empty(3L))
    println(empty(-3L))
    println(positive(4L))
    println(positive(-42L))
    println(positive(Long.MAX_VALUE))
}
