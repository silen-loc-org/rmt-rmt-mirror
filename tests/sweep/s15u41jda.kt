// `if (ch == 'z' || ch == 'q') continue` in loops: kotlinc switches on the local. Covers an `if` with an
// `else` (not switched here), a repeated constant, an `Int` local, a parameter, and a local that is captured.
fun skipChars(s: String): Int {
    var kept = 0
    for (ch in s) {
        if (ch == 'z' || ch == 'q') continue
        if (ch == 'q' || ch == 'z' || ch == 'x') {
            kept += 100
            continue
        }
        kept++
    }
    return kept
}

fun ints(n: Int): String {
    var out = ""
    var i = 0
    while (i < n) {
        if (i == 2 || i == 5 || i == 2) out += "[$i]"
        else out += i
        i++
    }
    return out
}

fun param(ch: Char): String {
    if (ch == 'a' || ch == 'b') return "ab"
    if (ch == 'c' || ch == 'd') {
        return "cd"
    }
    return "other"
}

fun captured(s: String): Int {
    var hits = 0
    val bump = { hits++ }
    for (ch in s) {
        if (ch == 'x' || ch == 'y') bump()
    }
    return hits
}

fun main() {
    println(skipChars("abzqxyc"))
    println(ints(8))
    for (c in "abcdz") println(param(c))
    println(captured("xaybxx"))
}
