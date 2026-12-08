fun a(xs: IntArray): String = xs.joinToString("") { x -> "$x" }

fun b(s: String): String {
    fun String.twice() = this + this
    return s.twice()
}

fun c(xs: IntArray): String {
    fun inner(v: Int) = v + 1
    return xs.joinToString("") { x -> "${inner(x)}" }
}

fun d(xs: IntArray): String = xs.joinToString(",") { x -> "<$x>" }

fun h(xs: IntArray): String {
    fun k(v: Int): String = xs.joinToString("") { x -> "${x + v}" }
    return k(1)
}

fun e(s: String): String {
    fun g() = s.length
    return "${g()}"
}

fun main() {
    val xs = intArrayOf(1, 2)
    println(a(xs) + b("x") + c(xs) + d(xs) + h(xs) + e("y"))
}
