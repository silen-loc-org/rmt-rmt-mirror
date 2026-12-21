// Loops over primitive iterator values and `Iterator` values (row 15u38a1): `for (x in it.iterator())`,
// `for (x in it)` over an `IntIterator`, primitive arrays' `iterator()`, a `String`'s `iterator()`.

class Pair2(val a: Int, val b: Int)

fun sumInts(xs: IntIterator): Int {
    var total = 0
    for (x in xs.iterator()) total += x
    return total
}

fun direct(xs: IntIterator): Int {
    var total = 0
    for (x in xs) total += x * 2
    return total
}

fun countDigits(s: String): Int {
    var n = 0
    for (c in s.iterator()) if (c.isDigit()) n++
    return n
}

fun letters(s: String): String {
    var out = ""
    for (c in s.iterator()) out = c + out
    return out
}

fun join(it: Iterator<String>): String {
    var out = ""
    for (x in it) out += x + ";"
    return out
}

fun sumArray(a: IntArray): Int {
    var t = 0
    for (x in a.iterator()) t += x
    return t
}

fun doubles(d: DoubleArray): Double {
    var t = 0.0
    for (x in d.iterator()) t += x
    return t
}

fun chars(c: CharArray): String {
    var out = ""
    for (x in c.iterator()) out += x
    return out
}

fun longs(l: LongArray): Long {
    var t = 0L
    for (x in l.iterator()) t += x
    return t
}

fun flags(z: BooleanArray): Int {
    var n = 0
    for (x in z.iterator()) if (x) n++
    return n
}

fun sumIterator(xs: Iterator<Int>): Int {
    var total = 0
    for (x in xs.iterator()) total += x
    return total
}

fun pairSum(ps: Iterator<Pair2>): Int {
    var total = 0
    for (p in ps.iterator()) total += p.a * p.b
    return total
}

fun main() {
    println(sumInts(intArrayOf(1, 2, 3).iterator()))
    println(direct(intArrayOf(4, 5).iterator()))
    println(countDigits("a1b22"))
    println(letters("abc"))
    println(join(listOf("a", "b").iterator()))
    println(sumArray(intArrayOf(4, 5, 6)))
    println(doubles(doubleArrayOf(1.5, 2.0)))
    println(chars(charArrayOf('x', 'y')))
    println(longs(longArrayOf(3L, 4L)))
    println(flags(booleanArrayOf(true, false, true)))
    println(sumIterator(listOf(1, 2).iterator()))
    println(pairSum(listOf(Pair2(2, 3), Pair2(4, 5)).iterator()))
}
