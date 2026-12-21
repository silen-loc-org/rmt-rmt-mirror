fun h(c: Boolean, x: Long): Any = if (c) StringBuilder().append("a") else x.toLong()

fun s(flag: Boolean, sb: StringBuilder): Any = if (flag) sb.append("e") else sb.append("f")

fun t(flag: Boolean, sb: StringBuilder): Any {
    return if (flag) sb.append("g") else sb.append("h")
}

fun main() {
    println(h(true, 1L))
    println(h(false, 2L))
    println(s(true, StringBuilder()))
    println(t(false, StringBuilder()))
}
