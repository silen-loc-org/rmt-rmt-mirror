// A loop body that ends with `if (local == c1 || local == c2) ...` (no `else`) is switched on the local. Covers a `for`
// over a String, a `while` with an Int local, a `for` range, a `while` whose then-branch returns, and a `Char` tail
// with a `break` in the then-branch.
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

fun rangeTail(n: Int): Int {
    var total = 0
    for (k in 0 until n) {
        if (k == 1 || k == 3 || k == 4) total += k * 10
    }
    return total
}

fun returning(n: Int): Int {
    var i = 0
    while (i < n) {
        i++
        if (i == 2 || i == 4) return i * 100
    }
    return -1
}

fun charBreak(s: String): String {
    var out = ""
    for (ch in s) {
        out += ch
        if (ch == 'a' || ch == 'b') break
    }
    return out
}

fun main() {
    println(countHits("xaybxx"))
    println(whileTail(8))
    println(rangeTail(6))
    println(returning(10))
    println(returning(1))
    println(charBreak("cdabe"))
}
