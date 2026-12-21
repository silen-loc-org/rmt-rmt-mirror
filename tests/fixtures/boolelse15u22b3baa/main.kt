fun a1(c: Boolean, d: Boolean): Int = when (c && d) { else -> 1 }

fun a2(c: Boolean, d: Boolean): Int {
    when (c && d) { else -> println("x") }
    return 2
}

fun b1(c: Boolean, d: Boolean): Int = when (c || d) { else -> 1 }

fun b2(c: Boolean, d: Boolean) {
    when (c || d) { else -> println("x") }
}

fun c1(c: Boolean): Int = when (!c) { else -> 1 }

fun c2(c: Boolean) {
    when (!c) { else -> println("x") }
}

fun d1(p: Int): Int = when (p > 1) { else -> 7 }

fun d2(p: Int) {
    when (p > 1) { else -> println("x") }
}

fun e1(a: Int, b: Int): Int = when (a == b) { else -> 7 }

fun e2(a: String, b: String): Int = when (a == b) { else -> 7 }

fun e3(a: Int, b: Int) {
    when (a == b) { else -> println("x") }
}

fun f1(x: Any): Int = when (x is String) { else -> 7 }

fun f2(x: Any) {
    when (x is String) { else -> println("x") }
}

fun g1(c: Boolean, d: Boolean): Int = when (c == d) { else -> 7 }

fun g2(p: Long): Int = when (p < 2L) { else -> 7 }

fun g3(p: Double): Int = when (p < 2.0) { else -> 7 }

fun g4(x: Any?): Int = when (x == null) { else -> 7 }

fun g5(x: Any?): Int = when (x != null) { else -> 7 }

fun foo(c: Boolean): Boolean = c

fun g6(c: Boolean): Int = when (!foo(c)) { else -> 7 }

fun g7(c: Boolean, d: Boolean, e: Boolean): Int = when (c && (d || e)) { else -> 7 }

fun g8(p: Char): Int = when (p == 'a') { else -> 7 }

fun g9(a: String, b: String): Int = when (a < b) { else -> 7 }

fun h1(c: Boolean, d: Boolean) {
    when (c && d) { else -> println("x") }
    println("y")
}

fun h2(p: Int): Int {
    return when (p > 1 &&
        p < 5) {
        else -> 7
    }
}

fun main() {
    println(a1(true, false))
    a2(true, true)
    println(b1(false, false))
    b2(false, true)
    println(c1(true))
    c2(false)
    println(d1(2))
    d2(0)
    println(e1(1, 1))
    println(e2("a", "b"))
    e3(2, 3)
    println(f1("s"))
    f2(3)
    println(g1(true, false))
    println(g2(1L))
    println(g3(3.0))
    println(g4(null))
    println(g5("x"))
    println(g6(true))
    println(g7(false, true, false))
    println(g8('a'))
    println(g9("a", "b"))
    h1(true, true)
    println(h2(3))
}
