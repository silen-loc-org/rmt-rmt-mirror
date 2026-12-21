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

fun fl(w: W<Long>, c: Boolean): Long = if (c) w.v else 0L

fun fd(w: W<Double>, c: Boolean): Double = if (c) w.v else 0.0

fun fz(w: W<Boolean>, c: Boolean): Boolean = if (c) w.v else false

fun fc(w: W<Char>, c: Boolean): Char = if (c) w.v else 'a'

fun el(w: W<Int?>): Int = w.v ?: 0

class Holder {
    val <T : Comparable<T>> List<T>.best: T get() = this.sorted()[0]
    fun bf(xs: List<Int>): Int = if (xs.best > 1) xs.best else 0
    fun bw(xs: List<Int>, k: Int): Int = when (k) {
        1 -> xs.best
        else -> 0
    }
}

class B<T : Comparable<T>>(val v: T)

fun bh(b: B<Int>): Int = if (b.v > 1) b.v else 0

fun main() {
    println(ch(W(4), false, true))
    println(ch(W(4), false, false))
    println(ws(W(9), 1))
    println(ws(W(9), 2))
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
    println(r(1))
    println(r(2))
    println(e(W(7), true))
    println(e(W(7), false))
    println(fl(W(5L), true))
    println(fl(W(5L), false))
    println(fd(W(2.5), true))
    println(fd(W(2.5), false))
    println(fz(W(true), true))
    println(fz(W(true), false))
    println(fc(W('z'), true))
    println(fc(W('z'), false))
    val n5: W<Int?> = W(5)
    val nn: W<Int?> = W(null)
    println(el(n5))
    println(el(nn))
    val w = W(5)
    val x: Int = if (w.v > 1) w.v else 0
    println(x)
    val hd = Holder()
    println(hd.bf(listOf(3, 1, 2)))
    println(hd.bf(listOf(0, 1, 2)))
    println(hd.bw(listOf(3, 1, 2), 1))
    println(hd.bw(listOf(3, 1, 2), 2))
    println(bh(B(5)))
    println(bh(B(0)))
}
