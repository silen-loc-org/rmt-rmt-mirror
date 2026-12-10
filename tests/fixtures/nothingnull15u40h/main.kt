fun a(flag: Boolean): Int? = if (flag) null else 5
fun b(flag: Boolean): Nothing? = if (flag) null else null
fun c(flag: Boolean): String {
    val v = if (flag) null else "x"
    return v ?: "d"
}
fun d(flag: Boolean) {
    println(if (flag) null else 5)
}
fun e(n: Int): Int? {
    val w = when (n) { 0 -> null; else -> 5 }
    return w
}
fun f(flag: Boolean, n: Int): Any? {
    return if (flag) null else n
}
fun main() {
    println(a(true)); println(a(false)); println(b(true)); println(c(true)); d(false); println(e(0)); println(e(1)); println(f(true, 1)); println(f(false, 2))
}
