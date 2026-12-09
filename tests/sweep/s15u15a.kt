import kotlin.math.abs
fun twice(n: Long): Long = n * 2
fun main() {
    println(abs(-3))
    println(abs(-3L))
    println(abs(-2.5))
    println(abs(-2.5f))
    val n = -7
    val d = abs(n)
    println(d + 1)
    println(twice(abs(-9L)))
    println(Math.max(3, 9))
    println(Math.min(3L, 9L))
}
