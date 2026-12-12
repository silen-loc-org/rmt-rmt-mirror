fun a(x: Boolean, y: Boolean): Int = x.compareTo(y)
fun b(): Int = true.compareTo(false)
fun b2(): Int = true.compareTo(true)
fun b3(): Int = false.compareTo(true)
fun c(v: Boolean?): Int? = v?.compareTo(false)
fun d(xs: List<Boolean?>): List<Int?> = xs.map { it?.compareTo(false) }
fun e(x: Boolean, y: Boolean): Boolean = x < y
fun f(x: Char, y: Char): Int = x.compareTo(y)
fun g(x: Boolean, y: Boolean): Int {
    if (x.compareTo(y) < 0) return 1
    return 0
}
fun h(x: Boolean): Boolean = x.compareTo(true) >= 0
fun i(x: Boolean, y: Boolean): Boolean = x > y
fun j(x: Boolean): Int = x.compareTo(false) * 10

fun main() {
    println(a(true, false))
    println(b())
    println(b2())
    println(b3())
    println(c(null))
    println(c(true))
    println(d(listOf(true, null, false)))
    println(e(false, true))
    println(f('a', 'b'))
    println(g(true, false))
    println(h(false))
    println(i(true, false))
    println(j(true))
}
