@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

inline fun <T> id(t: T): T = t

inline fun <T> pick(a: T, b: T, first: Boolean): T = if (first) a else b

inline fun <reified T> castOr(x: Any, fallback: T): T = if (x is T) x else fallback

fun showSku(s: Sku, n: Int) {
    println(id(s))
    println(pick(s, Sku("z"), n > 0))
    println(castOr(n, s))
}

fun showQty(q: Qty, x: String) {
    println(id(q))
    println(castOr(x, q))
}

fun main() {
    showSku(Sku("a"), 1)
    showSku(Sku("b"), 0)
    showQty(Qty(3), "x")
}
