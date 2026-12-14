@JvmInline value class Sku(val code: String)
@JvmInline value class Qty(val units: Int)

inline fun <T> id(t: T): T = t
inline fun <T> pick(a: T, b: T, first: Boolean): T = if (first) a else b
inline fun <reified T> castOr(x: Any, fallback: T): T = if (x is T) x else fallback

fun a2(s: Sku) { println(id(s)) }
fun b2(a: Sku, b: Sku, f: Boolean) { println(pick(a, b, f)) }
fun c2(x: Any, s: Sku) { println(castOr(x, s)) }
fun d2(q: Qty) { println(id(q)) }
fun f2(x: Any, q: Qty) { println(castOr(x, q)) }

fun main() {
    a2(Sku("a"))
    b2(Sku("x"), Sku("y"), false)
    c2(1, Sku("k"))
    d2(Qty(2))
    f2(5, Qty(6))
}
