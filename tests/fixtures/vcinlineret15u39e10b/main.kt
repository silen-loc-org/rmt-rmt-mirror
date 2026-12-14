@JvmInline value class Sku(val code: String)
@JvmInline value class Qty(val units: Int)

inline fun <T> id(t: T): T = t
inline fun <T> pick(a: T, b: T, first: Boolean): T = if (first) a else b

fun takeS(s: Sku): String = s.code
fun takeQ(q: Qty): Int = q.units

fun a1(s: Sku): String = takeS(id(s))
fun a3(s: Sku) { val x: Sku = id(s); println(x.code) }
fun b1(a: Sku, b: Sku, f: Boolean): String = takeS(pick(a, b, f))
fun b3(a: Sku, b: Sku, f: Boolean) { val x: Sku = pick(a, b, f); println(x.code) }
fun d1(q: Qty): Int = takeQ(id(q))
fun d3(q: Qty) { val x: Qty = id(q); println(x.units) }

fun main() {
    println(a1(Sku("a")))
    a3(Sku("c"))
    println(b1(Sku("x"), Sku("y"), true))
    b3(Sku("x"), Sku("y"), false)
    println(d1(Qty(1)))
    d3(Qty(3))
}
