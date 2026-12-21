fun a(c: Boolean, sb: StringBuilder, x: Long) {
    val v = if (c) sb.append("a") else x.toLong()
    println(v)
}

fun b(c: Boolean, sb: StringBuilder, x: Long) {
    println(if (c) sb.append("a") else x.toLong())
}

fun k(c: Boolean, sb: StringBuilder, x: Long): String {
    val v = if (c) sb.append("b") else x.toLong()
    return v.toString() + "!"
}

fun main() {
    val sb = StringBuilder()
    a(true, sb, 3L)
    b(false, sb, 4L)
    println(k(true, sb, 5L))
    println(k(false, sb, 6L))
}
