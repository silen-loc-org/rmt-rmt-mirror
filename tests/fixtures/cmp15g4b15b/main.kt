fun f(q: Double): String = if (q == 1.0) "" else "x"

fun g(q: Double, r: Double): Boolean = q != r

fun h(a: Long, b: Long): Boolean = a == b

fun k(a: Double): Boolean = a < 2.0

fun main() {
    println(f(1.0))
    println(g(1.0, 2.0))
    println(h(1L, 1L))
    println(k(3.0))
}
