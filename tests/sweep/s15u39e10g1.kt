@JvmInline value class Sku(val code: String)
fun mk(n: Int): Sku = Sku("s$n")
fun get(x: Sku): Int = x.code.length
class Box(val base: Int) {
    fun sz(k: Sku): Int = get(k) + base
}
fun <X> app(f: (Sku) -> X, t: Sku): X = f(t)
fun main() {
    val b = Box(10)
    val g: (Sku) -> Int = b::sz
    println(g(mk(2)))
    val u: (Box, Sku) -> Int = Box::sz
    println(u(b, mk(5)))
    println(app(b::sz, mk(6)))
}
