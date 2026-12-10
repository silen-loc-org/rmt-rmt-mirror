// `Char.code` (an `@InlineOnly` property) followed by a conversion: kotlinc marks the call's line again at the `i2l`.
const val MASK = 0xFFFF_FFFFL

fun fnv1a(s: String): Long {
    var h = 2166136261L
    for (ch in s) {
        h = h xor ch.code.toLong()
        h = (h * 16777619L) and MASK
    }
    return h
}

fun g(c: Char): Long {
    val h = 5L
    return h xor c.code.toLong()
}

fun f1(c: Char): Long = c.code.toLong()

fun f2(c: Char): Long {
    val x = c.code.toLong()
    return x
}

fun f3(c: Char): Long {
    return c.code.toLong()
}

fun f4(c: Char): Long {
    val y = 3L
    return y + c.code.toLong()
}

fun f5(c: Char): Long {
    val y = 3L
    return c.code.toLong() + y
}

fun f6(c: Char): Int {
    val y = 3
    return y + c.code.toLong().toInt()
}

fun f7(c: Char): String {
    return c.code.toLong().toString()
}

fun f8(s: String): Long {
    var h = 0L
    for (ch in s) {
        h += ch.code.toDouble().toLong()
    }
    return h
}

fun f9(c: Char, d: Char): Long {
    return c.code.toLong() * d.code.toLong()
}

fun main() {
    println(fnv1a("kotlin"))
    println(g('a'))
    println(f1('a'))
    println(f2('b'))
    println(f3('c'))
    println(f4('d'))
    println(f5('e'))
    println(f6('f'))
    println(f7('g'))
    println(f8("hi"))
    println(f9('h', 'i'))
}
