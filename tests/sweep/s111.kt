fun sumLongs(xs: LongArray): Long {
    var s = 0L
    for (x in xs) s += x
    return s
}

fun sumChars(xs: CharArray): Int {
    var s = 0
    for (x in xs) s += x.code
    return s
}

fun sumDoubles(xs: DoubleArray): Double {
    var s = 0.0
    for (x in xs) s += x
    return s
}

fun lengths(xs: Array<String>): Int {
    var s = 0
    for (x in xs) s += x.length
    return s
}

fun main() {
    println(sumLongs(longArrayOf(7L, 8L)))
    println(sumChars("ab".toCharArray()))
    println(sumDoubles(doubleArrayOf(0.5, 0.25)))
    println(lengths(arrayOf("x", "yz")))
    val ys = intArrayOf(1, 2, 3)
    var t = 0
    for (y in ys) t += y
    println(t)
}
