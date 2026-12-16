fun taken(x: Long): Long = run { x * 2L } + 1L

fun t2(x: Int): Int = run { x * 2 } + 1
fun t3(x: Int, y: Int): Int = run { x * 2 } * y
fun t4(x: Int): Int = x.let { it } - 1
fun t5(x: Double): Double = run { x * 2.0 } + 1.0
fun t6(x: Long): Long = run { x * 2L } + x
fun a1(x: Long): Long = x.let { it } - 1L
fun a2(x: Long): Long = run { x } * 3L
fun a3(x: Double): Double = run { x } / 2.0
fun a4(x: Long, y: Long): Long = run { x } - y
fun a5(x: Long): Long = run { x * 2L } + 1
fun a6(x: Int): Long = run { x }.toLong() + 1L
fun a7(x: Long): Long {
    val r = run { x * 2L } + 1L
    return r
}
fun a9(x: Long): Long = run { x * 2L } % 7L

fun main() {
    println(taken(3L))
    println(t2(3))
    println(t3(3, 4))
    println(t4(3))
    println(t5(3.0))
    println(t6(3L))
    println(a1(3L))
    println(a2(3L))
    println(a3(3.0))
    println(a4(3L, 1L))
    println(a5(3L))
    println(a6(3))
    println(a7(3L))
    println(a9(3L))
}
