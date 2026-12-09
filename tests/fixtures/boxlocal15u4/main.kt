fun f(): Int? = 4

fun h(x: Int): Int? = if (x > 0) x else null

fun main() {
    var n: Int? = f()
    println(n)
    val a: Any = 3
    println(a)
    val l: Long? = 5L
    println(l)
    val d: Any = 2.5
    println(d)
    val m: Int? = null
    println(m)
    var v: Int? = 5
    v = null
    println(v)
    val r = h(3)
    if (r != null) println(r * 2)
    println(h(-1))
}
