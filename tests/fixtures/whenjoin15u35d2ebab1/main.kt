fun a(c: Boolean, x: Long): Any {
    val sb = StringBuilder()
    val v = when { c -> sb.append("a"); else -> x.toLong() }
    return v
}

fun b(n: Int, x: Long): Any {
    val sb = StringBuilder()
    val v = when (n) { 1 -> sb.append("a"); else -> x }
    return v
}

fun c(flag: Boolean, x: Long) {
    val sb = StringBuilder()
    println(when { flag -> sb.append("a"); else -> x })
}

fun d(flag: Boolean, x: Long): Any = when { flag -> StringBuilder().append("a"); else -> x }

fun main() {
    println(a(true, 1L))
    println(b(2, 2L))
    c(false, 3L)
    println(d(false, 4L))
}
