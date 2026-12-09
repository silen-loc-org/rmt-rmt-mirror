fun foo(x: Int) {}

fun a(c: Char): Int {
    val k = c.code
    return k
}

fun h(c: Char): Int {
    if (c.code > 0) return 1
    return c.code
}

fun w(c: Char): Int {
    when (c.code) {
        65 -> return 1
    }
    return 0
}

fun e(c: Char): Boolean {
    return c.code == 65
}

fun g(c: Char) {
    foo(c.code)
}

fun s(c: Char): Int {
    val r = c.code
    if (r == 0) return 0
    return r + 1
}

fun main() {
    println(a('A'))
    println(h('A'))
    println(w('A'))
    println(e('A'))
    g('A')
    println(s('A'))
}
