// Sweep of rows 15u11b, 15u11d, 15u11e, 15u35j1b1 and 15u34f1: destructuring in `for` over map classes, arrays and
// underscores, an inherited Iterator, and a Long `when` mixing constants and ranges.
data class P(val x: Int, val y: String)

open class Counter : Iterator<Int> {
    var n = 0
    override fun hasNext() = n < 3
    override fun next(): Int = n++
}

open class Counter2 : Counter()

class Pair3 : Counter2() {
    override fun hasNext() = n < 2
}

fun maps(): String {
    val hm = HashMap<Int, String>()
    hm[1] = "a"
    hm[2] = "bb"
    var out = ""
    for ((k, v) in hm) out += "$k$v;"
    val lhm = linkedMapOf("x" to 1, "y" to 2)
    for ((k, v) in lhm) {
        if (k == "y") continue
        out += "$k$v;"
    }
    val tm = java.util.TreeMap<String, Int>()
    tm["q"] = 5
    tm["r"] = 6
    for ((_, v) in tm) out += "$v;"
    for ((k, _) in tm) out += "$k;"
    return out
}

fun arrays(): Int {
    var total = 0
    for ((a, b) in arrayOf(Pair(1, 2), Pair(3, 4))) total += a * b
    for ((x, y) in arrayOf(P(1, "a"), P(2, "bb"))) total += x + y.length
    for ((_, b) in arrayOf(Pair(5, 6))) total += b
    for ((a, _) in arrayOf(Pair(7, 8))) {
        if (a > 100) break
        total += a
    }
    return total
}

fun discards(list: List<Pair<String, Int>>): Int {
    var n = 0
    for ((_, _) in list) n++
    for ((_, _) in arrayOf(Pair(1, 2))) n++
    return n
}

fun inherited(): String {
    var out = ""
    for (i in Pair3()) out += "$i,"
    for (i in Counter2()) out += "$i;"
    return out
}

fun bands(v: Long): String = when (v) {
    0L -> "zero"
    1L, 2L, 3L -> "small"
    in 4L..100L -> "medium"
    in 101L..200L, 300L -> "big"
    else -> "large"
}

fun main() {
    println(maps())
    println(arrays())
    println(discards(listOf(Pair("a", 1), Pair("b", 2))))
    println(inherited())
    println(listOf(0L, 2L, 50L, 150L, 300L, 1000L).map { bands(it) })
}
