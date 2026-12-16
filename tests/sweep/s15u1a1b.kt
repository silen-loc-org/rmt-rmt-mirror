inline fun ti2(i: Int): Int = i * 2 + 1

inline fun tiSq(i: Int): Int {
    val sq = i * i
    return sq - 1
}

inline fun Int.tiTwice(): Int = this * 2

fun tiArray(): String {
    val a = Array(3, ::ti2)
    return a.joinToString()
}

fun tiSum(): Int {
    val a = Array(4, ::tiSq)
    var total = 0
    for (x in a) total += x
    return total
}

fun tiExt(): String {
    val b = Array(3, Int::tiTwice)
    return b.joinToString()
}

fun main() {
    println(tiArray())
    println(tiSum())
    println(tiExt())
    val c = Array(2, ::ti2)
    println(c[1] + 10)
    val d = IntArray(3, ::ti2)
    println(d[2])
}
