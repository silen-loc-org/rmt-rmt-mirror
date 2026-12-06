fun k(s: Long?, t: Long): Boolean = s?.let { t >= it } ?: false

fun e(b: Boolean?) = b == true

fun e2(s: String?, c: Boolean?) = (s?.let { it.length > 2 } ?: c) == true

fun main() {
    println(k(null, 1))
    println(e(true))
    println(e2("abc", null))
}
