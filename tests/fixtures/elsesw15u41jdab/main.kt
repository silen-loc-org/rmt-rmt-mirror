// `if (a == c1 || a == c2) x else y` as a statement: kotlinc switches on the local, with the `else` as the default.
fun ints(n: Int): String {
    var out = ""
    var i = 0
    while (i < n) {
        if (i == 2 || i == 5) out += "[$i]"
        else out += i
        i++
    }
    return out
}

fun chars(s: String): Int {
    var kept = 0
    for (ch in s) {
        if (ch == 'z' || ch == 'q') kept += 100
        else kept++
    }
    return kept
}

fun param(ch: Char): String {
    var out = "none"
    if (ch == 'a' || ch == 'b') out = "ab"
    else out = "other"
    return out
}

fun main() {
    println(ints(8))
    println(chars("abzqxyc"))
    println(param('a'))
    println(param('c'))
}
