// A `when` over a `Long` with constant conditions and range conditions together: each constant is an `lcmp` test
// and each range a materialized value, as kotlinc makes them.
fun bucket(v: Long): String = when (v) {
    0L -> "zero"
    1L, 2L, 3L -> "small"
    in 4L..100L -> "medium"
    else -> "large"
}

fun band(v: Long): Int {
    return when (v) {
        in 0L..9L -> 1
        -1L -> 2
        in 10L..20L, 25L -> 3
        else -> 0
    }
}

fun main() {
    println(listOf(0L, 2L, 50L, 1000L).map { bucket(it) })
    println(listOf(-1L, 5L, 12L, 25L, 99L).map { band(it) })
}
