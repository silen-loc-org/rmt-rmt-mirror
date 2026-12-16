fun a1(x: Long): Long = x.let { it } - 1L
fun a2(x: Long): Long = run { x } * 3L
fun a3(x: Double): Double = run { x } / 2.0
fun a4(x: Long, y: Long): Long = run { x } - y
fun a5(x: Long): Long = run { x * 2L } + 1
fun a6(x: Int): Long = run { x }.toLong() + 1L
fun a7(x: Long): Long { val r = run { x * 2L } + 1L; return r }
fun a9(x: Long): Long = run { x * 2L } % 7L

fun main() {
    println(a1(3L)); println(a2(3L)); println(a3(3.0)); println(a4(3L, 1L))
    println(a5(3L)); println(a6(3)); println(a7(3L)); println(a9(3L))
}
