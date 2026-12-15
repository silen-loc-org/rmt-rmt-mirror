data class P(val a: Int, val b: String)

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

fun skipFirst(): Int {
    var total = 0
    for ((_, b) in arrayOf(Pair(5, 6))) total += b
    return total
}

fun lists(): Int {
    var total = 0
    for ((_, b) in listOf(Pair(5, 6))) total += b
    for ((a, b) in listOf(Pair(7, 8))) total += a + b
    return total
}

fun main() {
    println(arrays())
    println(skipFirst())
    println(lists())
}
