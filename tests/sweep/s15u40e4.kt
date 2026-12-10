@JvmInline
value class Qty(val units: Int)

fun main() {
    val a: (Qty) -> String = { "v=$it" }
    println(a(Qty(1)))
    val b: (Qty) -> Qty = { val x = it; x }
    println(b(Qty(2)).units)
    val c: (Qty) -> Boolean = { it == Qty(3) }
    println(c(Qty(3)))
    val d: (Qty) -> Int = { when (it.units) { 4 -> 40; else -> 0 } }
    println(d(Qty(4)))
    val e: (Qty) -> List<Qty> = { listOf(it, it) }
    println(e(Qty(5)))
    val f: (Qty) -> Int = { if (it.units > 2) it.units else -it.units }
    println(f(Qty(6)))
    val g: (Qty) -> Qty = { if (it.units > 100) Qty(0) else it }
    println(g(Qty(7)).units)
    val h: (Qty) -> Any = { it }
    println(h(Qty(8)))
    val k: (Qty) -> Unit = { println(it) }
    k(Qty(9))
    val m: (Qty, Qty) -> Int = { p, q -> p.units + q.units }
    println(m(Qty(1), Qty(2)))
    val n: (Qty) -> Int = { q -> run { q.units * 3 } }
    println(n(Qty(3)))
    val o: (Qty) -> Int = { it.hashCode() }
    println(o(Qty(4)) == Qty(4).hashCode())
}
