// Long values compared with Int constants (`Int.MAX_VALUE`, `Int.MIN_VALUE`, literals), Long constants of every
// kind (0L, 1L, -1L, Int.MAX_VALUE as a Long literal, Long.MAX_VALUE), and Int constants converted to Long.
fun overflows(s: Long): Boolean = s > Int.MAX_VALUE || s < Int.MIN_VALUE

fun fits(s: Long): Boolean = s <= Int.MAX_VALUE && s >= Int.MIN_VALUE

fun big(): Long = 2147483647L

fun half(): Long = 2147483648L

fun unit(): Long = 1L

fun none(): Long = 0L

fun minus(): Long = -1L

fun top(): Long = Long.MAX_VALUE

fun asDouble(d: Double): Boolean = d > Int.MAX_VALUE

fun main() {
    println(overflows(3L))
    println(overflows(2147483648L))
    println(overflows(-2147483649L))
    println(fits(2147483647L))
    println(big() + unit() + none() + minus())
    println(half())
    println(top())
    println(asDouble(1.0))
    println(5.toLong() + Int.MAX_VALUE.toLong())
}
