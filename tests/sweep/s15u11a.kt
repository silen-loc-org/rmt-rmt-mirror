data class Pt(val x: Int, val y: String)

fun sumIdx(list: List<Int>): Int {
    var total = 0
    for ((i, x) in list.withIndex()) {
        if (x == 2) continue
        if (x > 9) break
        total += i * x
    }
    return total
}

fun plain(list: List<String>) {
    for (p in list.withIndex()) println(p.index)
}

fun mapPlain(map: Map<Int, String>) {
    for (e in map) println(e.value)
}

fun mapBreak(map: Map<String, Int>): Int {
    var n = 0
    for ((k, v) in map) {
        if (k == "x") continue
        n += v
    }
    return n
}

fun pts(list: List<Pt>): Int {
    var n = 0
    for ((x, y) in list) {
        if (y == "skip") continue
        n += x
    }
    return n
}

fun main() {
    println(sumIdx(listOf(1, 2, 3, 4)))
    plain(listOf("a", "b"))
    mapPlain(mapOf(1 to "a"))
    println(mapBreak(mapOf("x" to 1, "y" to 2)))
    println(pts(listOf(Pt(1, "a"), Pt(2, "skip"))))
}
