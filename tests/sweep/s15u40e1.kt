@JvmInline value class Sku(val code: String)
fun mk(n: Int): Sku = Sku("s$n")
fun get(x: Sku): Int = x.code.length
fun <X> app(f: (Sku) -> X, t: Sku): X = f(t)
fun appI(f: (Sku) -> Int, t: Sku): Int = f(t) + 1
fun main() {
    val h: (Sku) -> Int = { x -> get(x) * 2 }
    println(h(mk(3)))
    println(app(h, mk(4)))
    println(appI(h, mk(5)))
    println(app({ x: Sku -> get(x) + 1 }, mk(6)))
}
