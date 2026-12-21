// Statement `if`s with value branches (the join's pop goes with pure sources) and discarded constants that end inline
// `Unit` lambda bodies; the values are read back so a VerifyError or a wrong branch shows at run time.
fun f(x: Int): Int = x + 1
fun g(x: Int): Int = x * 2
fun h(x: String): String = x + "!"

fun pick(c: Boolean, x: Int, y: Int): Int {
    var r = 0
    if (c) x else y
    r += if (c) x else y
    return r
}

fun cst(c: Boolean, x: Int): Int {
    var r = 0
    if (c) f(x) else 7
    r += if (c) 7 else f(x)
    return r
}

fun mixed(c: Boolean, x: Int): Int {
    if (c) { println("in $x"); x } else f(x)
    if (c) { println("out $x"); f(x) } else 9
    return x
}

fun strings(c: Boolean, s: String, t: String): String {
    if (c) s else t
    if (c) h(s) else "k"
    return if (c) "k" else h(t)
}

fun conditions(c: Boolean, x: Int, y: Int): Int {
    if (c && x > 0) x else y
    return if (c || x > 3) f(y) else x
}

fun lambdas(s: String): String {
    val h1: String? = s.also { null }
    val k1: String = s.also { 5 }
    val m1: String = s.also { "t" }
    val n1: String = s.also { k1 }
    return "$h1 $k1 $m1 $n1"
}

fun main() {
    println(pick(true, 1, 2))
    println(pick(false, 1, 2))
    println(cst(true, 3))
    println(cst(false, 3))
    println(mixed(true, 4))
    println(mixed(false, 4))
    println(strings(true, "a", "b"))
    println(strings(false, "a", "b"))
    println(conditions(true, 1, 2))
    println(conditions(false, 5, 2))
    println(lambdas("z"))
    println(g(f(1)))
}
