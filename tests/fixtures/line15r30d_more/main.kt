fun foo(x: Int, y: Int) {}

fun p1(c: Char): Int {
    if (c.code > 1) return 1
    return 0
}

fun p2(c: Char): Int {
    if (c.code == 65) return 1
    return 0
}

fun p3(c: Char): Int {
    val k = c.code + 1
    return k
}

fun p4(c: Char) {
    foo(c.code, 1)
}

fun p5(c: Char): Int {
    when (c.code) {
        65 -> return 1
        66 -> return 2
    }
    return 0
}

fun p6(c: Char): Int {
    val k = c.code
    if (k > 0) return 1
    return k
}
