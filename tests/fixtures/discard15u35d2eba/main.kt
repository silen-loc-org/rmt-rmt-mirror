class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

fun f(x: Int): Int = x * 2
fun g(x: Int): Int = x + 3
fun s(x: Int): String = "s$x"
fun l(x: Int): Long = x.toLong() + 1L
fun big(x: Int): Long = x.toLong() * 3L
fun n(x: Int): Int? = if (x > 0) x else null

fun intIf(c: Boolean, x: Int) {
    if (c) f(x) else g(x)
    println("a")
}

fun longIf(c: Boolean, x: Int) {
    if (c) big(x) else big(x + 1)
    println("b")
}

fun strIf(c: Boolean, x: Int) {
    if (c) s(x) else s(x + 1)
    println("c")
}

fun mixedIf(c: Boolean, x: Int) {
    if (c) f(x) else s(x)
    println("d")
}

fun nullableIf(c: Boolean, x: Int) {
    if (c) f(x) else n(x)
    println("e")
}

fun blockIf(c: Boolean, x: Int) {
    if (c) { println("q"); f(x) } else { g(x) }
    println("f")
}

fun chainIf(c: Boolean, d: Boolean, x: Int) {
    if (c) f(1) else if (d) f(2) else g(3)
    println("h")
}

fun mixedNumIf(c: Boolean, x: Int) {
    if (c) f(x) else l(x)
    println("i")
}

fun unitTail(c: Boolean, x: Int) {
    if (c) f(x) else g(x)
}

fun main() {
    intIf(true, 1)
    longIf(false, 2)
    strIf(true, 3)
    mixedIf(false, 4)
    nullableIf(true, 5)
    blockIf(true, 6)
    chainIf(false, true, 7)
    mixedNumIf(false, 8)
    unitTail(true, 9)
    val it = Countdown(4)
    val c = it.hasNext()
    if (c) it.next() else it.next()
    if (c) { it.next() } else { it.next() }
    when {
        c -> it.next()
        else -> it.next()
    }
    println("z")
}
