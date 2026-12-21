class W<T>(val v: T)

fun f(w: W<Int>): Int = if (w.v > 1) w.v else 0

fun g(w: W<Int>, k: Int): Int = when (k) {
    1 -> w.v
    else -> 0
}

fun h(w: W<Int>): Int {
    if (w.v > 1) return w.v
    return 0
}

fun inc(x: Int): Int = x + 1

fun a(w: W<Int>): Int = inc(if (w.v > 1) w.v else 0)

fun <T> id(x: T): T = x

fun q(c: Boolean): Int = if (c) id(5) else 0

fun r(c: Int): Int = when (c) {
    1 -> id(5)
    else -> 0
}

fun e(w: W<Int>, c: Boolean): Int = if (c) 0 else w.v

fun ch(w: W<Int>, a: Boolean, b: Boolean): Int = if (a) w.v else if (b) w.v else 0

fun ws(w: W<Int>, k: Int): Int = when (k) {
    1 -> 0
    else -> w.v
}

fun main() {
    println(ch(W(4), false, true))
    println(ch(W(4), false, false))
    println(ws(W(9), 1))
    println(ws(W(9), 2))
    println(r(1))
    println(r(2))
    println(e(W(7), true))
    println(e(W(7), false))
    println(f(W(5)))
    println(f(W(0)))
    println(g(W(5), 1))
    println(g(W(5), 2))
    println(h(W(5)))
    println(h(W(0)))
    println(a(W(5)))
    println(a(W(0)))
    println(q(true))
    println(q(false))
    val w = W(5)
    val x: Int = if (w.v > 1) w.v else 0
    println(x)
}
