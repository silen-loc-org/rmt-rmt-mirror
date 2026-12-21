// `for (x in it.iterator())` over a primitive iterator value, an array's `iterator()`, a `String`'s `iterator()`, an
// `Iterator` value and an `Iterator<Int>` parameter (row 15u38a1).
fun sumInts(xs: IntIterator): Int {
    var total = 0
    for (x in xs.iterator()) total += x
    return total
}

fun countDigits(s: String): Int {
    var n = 0
    for (c in s.iterator()) if (c.isDigit()) n++
    return n
}

fun join(it: Iterator<String>): String {
    var out = ""
    for (x in it) out += x
    return out
}

fun sumArray(a: IntArray): Int {
    var t = 0
    for (x in a.iterator()) t += x
    return t
}

fun sumIterator(xs: Iterator<Int>): Int {
    var total = 0
    for (x in xs.iterator()) total += x
    return total
}

fun main() {
    println(sumInts(intArrayOf(1, 2, 3).iterator()))
    println(countDigits("a1b22"))
    println(join(listOf("a", "b").iterator()))
    println(sumArray(intArrayOf(4, 5, 6)))
    println(sumIterator(listOf(1, 2).iterator()))
}
