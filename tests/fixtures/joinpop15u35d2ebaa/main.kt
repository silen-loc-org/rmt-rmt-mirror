// Statement `if` whose branches are values: the join's pop goes with pure sources (kotlinc's pop-backward propagation).
fun f(x: Int): Int = x + 1
fun g(x: Int): Int = x * 2
fun h(x: String): String = x + "!"

fun pick(c: Boolean, x: Int, y: Int) {
    if (c) x else y
}

fun sp(c: Boolean, x: String, y: String) {
    if (c) x else y
}

fun lp(c: Boolean, x: Long, y: Long) {
    if (c) x else y
}

fun dp(c: Boolean, x: Double, y: Double) {
    if (c) x else y
}

fun cst(c: Boolean, x: Int) {
    if (c) f(x) else 7
}

fun v1(c: Boolean, x: Int) { if (c) x else f(x) }
fun v2(c: Boolean, x: Int) { if (c) f(x) else x }
fun v3(c: Boolean, x: Int) { if (c) 7 else f(x) }
fun v4(c: Boolean, x: Int) { if (c) f(x) else 7 }
fun v5(c: Boolean, x: Int) { if (c) f(x) else g(x) }
fun v6(c: Boolean, x: Int) { if (c) 7 else 8 }
fun v7(c: Boolean, x: Int, y: Int) { if (c && x > 0) x else y }
fun v8(c: Boolean, x: Int) { if (c) { println(x); f(x) } else 7 }
fun v9(c: Boolean, x: Int) { if (c) { println(x); x } else f(x) }
fun w1(c: Boolean, s: String, t: String) { if (c) s else t }
fun w2(c: Boolean, s: String) { if (c) h(s) else "k" }
fun w3(c: Boolean, s: String) { if (c) "k" else h(s) }
fun w4(c: Boolean, s: String) { if (c) s else h(s) }
fun w5(c: Boolean, s: String?) { if (c) s else null }
fun w6(c: Boolean, s: String?) { if (c) null else h(s!!) }
fun w8(c: Boolean, x: Boolean, y: Boolean) { if (c) x else y }
fun z1(c: Boolean, x: Int) { if (c) { println(x) } else { println(7) } }

fun main() {
    pick(true, 1, 2); sp(true, "a", "b"); lp(true, 1L, 2L); dp(true, 1.0, 2.0); cst(false, 3)
    v1(true, 1); v2(true, 1); v3(true, 1); v4(true, 1); v5(true, 1); v6(true, 1); v7(true, 1, 2); v8(true, 1); v9(false, 1)
    w1(true, "a", "b"); w2(true, "a"); w3(false, "a"); w4(true, "a"); w5(true, "a"); w6(false, "a"); w8(true, true, false); z1(true, 1)
}
