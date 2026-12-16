fun a8(x: Long): Long = run { x * 2L } + run { 1L }
fun b8(x: Int): Int = run { x * 2 } + run { 1 }
fun c8(x: Double): Double = run { x * 2.0 } + run { 1.0 }

fun main() {
    println(a8(3L))
    println(b8(3))
    println(c8(3.0))
}
