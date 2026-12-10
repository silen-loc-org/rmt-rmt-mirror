@JvmInline
value class K(val s: String)
fun sz(k: K): Int = k.s.length
class Holder<T>(val f: (T) -> Int) {
    fun run(x: T): Int = f(x)
}
fun main() {
    val xs = listOf(K("a"), K("bb"))
    println(xs.map { Holder<K>(::sz).run(it) })
    println(Holder<K>(::sz).run(K("abc")))
    val g: (K) -> Int = ::sz
    println(g(K("ab")))
}
