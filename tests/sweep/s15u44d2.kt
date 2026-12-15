data class Q(val a: Int, val b: String)

fun pairs(): Int {
    var total = 0
    for ((a, b) in arrayOf(Pair(2, 3), Pair(4, 5))) total += a * b
    for ((_, b) in arrayOf(Pair(6, 7))) total += b
    for ((x, _) in listOf(Pair(8, 9))) total += x
    return total
}

fun quads(): String {
    var s = ""
    for ((n, t) in arrayOf(Q(1, "x"), Q(2, "yy"))) s += "$n$t"
    for ((_, t) in arrayOf(Q(3, "z"))) s += t
    return s
}

fun main() {
    println(pairs())
    println(quads())
}
