fun sumInts(xs: IntArray): Int {
    var s = 0
    for (x in xs) s += x
    return s
}

fun literal(): Int {
    var s = 0
    for (x in intArrayOf(3, 1, 2)) s += x
    return s
}

fun longs(xs: LongArray): Long {
    var s = 0L
    for (x in xs) s += x
    return s
}

fun chars(xs: CharArray): Int {
    var s = 0
    for (x in xs) s += x.code
    return s
}

fun doubles(xs: DoubleArray): Double {
    var s = 0.0
    for (x in xs) s += x
    return s
}

fun strings(xs: Array<String>): Int {
    var s = 0
    for (x in xs) s += x.length
    return s
}

fun stringsOf(): Int = strings(arrayOf("x", "yz"))

fun literalStrings(): Int {
    var s = 0
    for (x in arrayOf("a", "bc")) s += x.length
    return s
}

fun varArray(xs: IntArray): Int {
    var ys = xs
    var s = 0
    for (x in ys) s += x
    return s
}

fun evens(xs: IntArray): Int {
    var n = 0
    for (x in xs) {
        if (x % 2 == 0) n += 1
    }
    return n
}

fun main() {
    println(sumInts(intArrayOf(1, 2, 3)))
    println(literal())
    println(longs(longArrayOf(7L, 8L)))
    println(chars("ab".toCharArray()))
    println(doubles(doubleArrayOf(0.5, 0.25)))
    println(stringsOf())
    println(literalStrings())
    println(varArray(intArrayOf(9, 10)))
    println(evens(intArrayOf(1, 2, 4)))
}
