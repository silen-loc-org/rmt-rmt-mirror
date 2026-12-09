fun g(x: Int) = x + 1

fun h(x: Int): Int? = if (x > 0) x else null

fun main() {
    val n: Int? = 5
    if (n != null) println(n + 1)
    val m: Int? = null
    println(m == null)
    var v: Int? = 7
    println(v!! + 1)
    if (v != null) println(g(v))
    v = null
    println(v == null)
    val r = h(4)
    if (r != null) println(r * 2)
    println(h(-1) ?: -9)
}
