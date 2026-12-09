fun q(x: Long) = x

fun main() {
    val n = 3
    println(q(1 + 2))
    println(q(2 * 3))
    println(q(if (n > 1) 1 else 2))
    println(q(when (n) { 1 -> 4; else -> 5 }))
    val x: Long = 1 + 2
    println(x)
}
