fun a(c: Boolean, x: Long): Any {
    val sb = StringBuilder()
    val v = when { c -> sb.append("a"); else -> x.toLong() }
    return v
}

fun b(n: Int, x: Long): Any {
    val sb = StringBuilder()
    val v = when (n) { 1 -> sb.append("b"); else -> x }
    return v
}

fun c(flag: Boolean, x: Long) {
    val sb = StringBuilder()
    println(when { flag -> sb.append("c"); else -> x })
}

fun d(flag: Boolean, x: Long): Any = when { flag -> StringBuilder().append("d"); else -> x }

fun e(flag: Boolean, sb: StringBuilder): Any = if (flag) sb.append("e") else sb.append("f")

fun f(flag: Boolean, sb: StringBuilder): Any {
    return if (flag) sb.append("g") else sb.append("h")
}

fun g(c: Boolean, x: Long) {
    val v: java.io.Serializable = if (c) StringBuilder().append("a") else x.toLong()
    println(v)
}

fun k(c: Boolean, x: Long): java.io.Serializable {
    val v: java.io.Serializable = if (c) StringBuilder().append("a") else x.toLong()
    return v
}

fun h(c: Boolean, x: Long): Any = if (c) StringBuilder().append("a") else x.toLong()

fun main() {
    g(false, 9L)
    println(k(true, 10L))
    println(h(false, 11L))
    println(a(true, 1L))
    println(a(false, 2L))
    println(b(1, 3L))
    println(b(2, 4L))
    c(false, 5L)
    c(true, 6L)
    println(d(true, 7L))
    println(d(false, 8L))
    println(e(true, StringBuilder()))
    println(f(false, StringBuilder()))
}
