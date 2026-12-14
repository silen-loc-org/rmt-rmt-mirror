@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

inline fun <T> id(t: T): T = t

inline fun <T> pick(a: T, b: T, first: Boolean): T = if (first) a else b

fun takeS(s: Sku): String = s.code + "!"

fun takeQ(q: Qty): Int = q.units * 2

fun useSku(s: Sku, n: Int) {
    val x: Sku = id(s)
    println(x.code + n)
    println(takeS(id(s)))
    println(takeS(pick(s, Sku("z"), n > 0)))
}

fun useQty(q: Qty) {
    println(takeQ(id(q)))
    val y: Qty = id(q)
    println(y.units)
}

fun main() {
    useSku(Sku("a"), 1)
    useSku(Sku("b"), 0)
    useQty(Qty(3))
    val w: Sku = id(Sku("e"))
    println(w.code)
    println(takeS(id(Sku("f"))))
    println(takeS(pick(Sku("c"), Sku("d"), false)))
    println(takeQ(id(Qty(7))))
}
