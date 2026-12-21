fun a(c: Boolean, sb: StringBuilder, x: Long) {
    val v = if (c) sb.append("a") else x.toLong()
    println(v)
}

fun b(c: Boolean, sb: StringBuilder, x: Long) {
    println(if (c) sb.append("a") else x.toLong())
}

fun e(sb: StringBuilder, x: Long) {
    val v = listOf(sb, 1L)
    println(v)
}

fun f(c: Boolean) {
    val v = if (c) "a" else 1
    println(v)
}

fun main() {
    val sb = StringBuilder()
    a(true, sb, 3L)
    b(false, sb, 4L)
    e(sb, 6L)
    f(false)
}
