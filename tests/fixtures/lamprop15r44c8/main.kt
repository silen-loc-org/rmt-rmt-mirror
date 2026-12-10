class Counter {
    var n = 5
    var big = 3L
    var d = 1.5
    var s: Short = 2
}

fun a(c: Counter) {
    c.run { n-- }
}

fun b(c: Counter): Int {
    return c.run { n++ }
}

fun d(c: Counter) {
    run { c.n++ }
}

fun e(c: Counter): Int {
    val r = run { c.n++ }
    return r
}

fun wa(c: Counter) {
    c.run { big++ }
}

fun wb(c: Counter) {
    c.run { d-- }
}

fun we(c: Counter): Long {
    return c.run { big-- }
}

fun wf(c: Counter): Double {
    return c.run { d++ }
}

fun wg(c: Counter) {
    c.run { s++ }
}

fun main() {
    val c = Counter()
    a(c)
    println(b(c))
    d(c)
    println(e(c))
    println(c.n)
    wa(c)
    wb(c)
    println(we(c))
    println(wf(c))
    wg(c)
    println(c.big)
}
