@JvmInline value class Qty(val units: Int)
fun mk(n: Int): Qty = Qty(n)
fun get(x: Qty): Int = x.units
fun <X> app(f: (Int) -> X, n: Int): X = f(n)
fun appT(f: (Int) -> Qty, n: Int): Int = get(f(n))
fun main() {
    val r: (Int) -> Qty = { mk(it + 1) }
    println(get(r(4)))
    println(get(app(r, 5)))
    println(appT(r, 6))
    val r2 = { n: Int -> mk(n * 2) }
    println(get(r2(7)))
}
