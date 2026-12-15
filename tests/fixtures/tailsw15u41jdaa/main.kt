// An `if` without `else` as the last statement of a loop body, its condition a `||` chain of `local == constant`:
// kotlinc switches on the local, as it does mid-body. Covers a `for` over a String, a `while` with an Int local, a
// `for` over a List (an iterator loop), and a then-branch that returns.
fun countHits(s: String): Int {
    var hits = 0
    for (ch in s) {
        if (ch == 'x' || ch == 'y') hits++
    }
    return hits
}

fun whileTail(n: Int): String {
    var out = ""
    var i = 0
    while (i < n) {
        i++
        if (i == 2 || i == 5) out += "[$i]"
    }
    return out
}

fun firstHit(s: String): Int {
    for (ch in s) {
        if (ch == 'x' || ch == 'y') return 1
    }
    return 0
}

fun listHit(xs: List<Int>): Int {
    var n = 0
    for (x in xs) {
        n++
        if (x == 2 || x == 3) return n * 10
    }
    return -1
}

fun whileReturn(n: Int): Int {
    var i = 0
    while (i < n) {
        i++
        if (i == 2 || i == 4) return i * 100
    }
    return -1
}

fun main() {
    println(countHits("xaybxx"))
    println(whileTail(8))
    println(firstHit("abx"))
    println(listHit(listOf(1, 2, 3)))
    println(whileReturn(10))
}
