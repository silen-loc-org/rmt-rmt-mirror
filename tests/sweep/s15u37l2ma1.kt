class W<T>(val v: T)
fun f(w: W<Int?>): Int = w.v ?: 0
fun fl(xs: List<Int?>): Int = xs.size
fun g(xs: MutableList<Int?>): Int = xs.size
fun h(p: Pair<Int?, Any>): Any = p.second
fun k(a: Array<Int?>): Int = a.size
fun m(w: W<Int?>): Int = w.v ?: 0
fun <T> id(x: T): T = x
fun ov(w: W<Int?>): Int = w.v ?: 1
fun ov(s: String): Int = s.length
fun q(w: W<Int?>): Int = 1
class V<T>(val v: T)
fun q(w: V<String>): Int = 2
fun main() {
    println(f(W(5)))
    println(fl(listOf(5)))
    println(g(mutableListOf(5)))
    println(h(Pair(1, "a")))
    println(k(arrayOf(1)))
    println(m(W(null)))
    println(id<W<Int?>>(W(5)).v)
    println(ov(W(5)))
    println(ov("abc"))
    println(q(W(5)))
    println(q(V("x")))
}
