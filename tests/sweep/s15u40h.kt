fun take(x: Int?): String = "t$x"
fun takeL(x: Long?): String = "L$x"
fun takeC(x: Char?): String = "C$x"
fun takeB(x: Boolean?): String = "B$x"
fun g(f: Boolean) = if (f) null else 5
fun g2(f: Boolean): Long? = if (f) 7L else null
fun g3(f: Boolean) = if (f) null else 'c'
fun g4(f: Boolean) = if (f) true else null
fun v1(f: Boolean): Int? {
    val v = if (f) null else 5
    return v
}
fun arg(f: Boolean): String = take(if (f) null else 5)
fun argL(f: Boolean): String = takeL(if (f) 3L else null)
fun argC(f: Boolean): String = takeC(if (f) null else 'z')
fun argB(f: Boolean): String = takeB(if (f) false else null)
fun w(n: Int): Int? = when (n) {
    0 -> null
    else -> 9
}
fun w2(n: Int): String = take(when (n) { 1 -> null; else -> n })
fun dbl(f: Boolean): Double? = if (f) null else 2.5
fun main() {
    println(g(true)); println(g(false)); println(g2(true)); println(g3(false)); println(g4(false))
    println(v1(true)); println(v1(false)); println(arg(true)); println(argL(false)); println(argC(true)); println(argB(false))
    println(w(0)); println(w(4)); println(w2(1)); println(w2(2)); println(dbl(true)); println(dbl(false))
}
