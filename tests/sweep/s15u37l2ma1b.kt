class W<T>(val v: T)
class V<T>(val v: T)
fun f(w: W<String?>): String = w.v ?: "n"
fun g(w: W<Int?>): Int = w.v ?: 0
fun h(w: W<CharSequence>): Int = w.v.length
fun m(w: W<Any?>): Any? = w.v
fun ov(w: W<Int>): Int = 1
fun ov(v: V<String?>): Int = 2
fun main() {
    println(f(W("a")))
    val x = 4
    println(g(W(x)))
    println(h(W("abc")))
    println(m(W(x)))
    val s: String? = null
    println(f(W(s)))
    println(ov(W(x)))
    println(ov(V("q")))
    val name = "zz"
    println(f(W(name)))
    val pr = "k" to W(x)
    println(pr.second.v + 1)
    val lookup = listOf(W("a"), W("b")).associate { it.v to W(it.v.length) }
    println(lookup["a"]?.v)
}
