fun big(): Long = 2147483647L

fun neg(): Long = -2147483648L

fun small(): Long = 1L

fun zero(): Long = 0L

fun other(): Long = 5L

fun widened(): Long = 7

fun main() {
    println(big())
    println(neg())
    println(small())
    println(zero())
    println(other())
    println(widened())
    val a = 2147483647L
    println(a + 1L)
    println(a)
    val b = 1000L
    println(b * 2)
    println(-1L)
    println(2147483648L)
}
