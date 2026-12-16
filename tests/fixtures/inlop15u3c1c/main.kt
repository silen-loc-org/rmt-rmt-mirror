fun taken(x: Long): Long = run { x * 2L } + 1L

fun t2(x: Int): Int = run { x * 2 } + 1
fun t3(x: Int, y: Int): Int = run { x * 2 } * y
fun t4(x: Int): Int = x.let { it } - 1
fun t5(x: Double): Double = run { x * 2.0 } + 1.0
fun t6(x: Long): Long = run { x * 2L } + x

fun main() {
    println(taken(3L))
    println(t2(3))
    println(t3(3, 4))
    println(t4(3))
    println(t5(3.0))
    println(t6(3L))
}
