fun twice(n: Int): Int = n * 2

fun label(s: String, n: Long): String = s + n

fun check(b: Boolean): Boolean = !b

fun main() {
    val f = ::twice
    val g = ::label
    val h = ::check
    println(f(4))
    println(g("a", 2L))
    println(h(true))
}
