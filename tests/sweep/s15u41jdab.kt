// `if (a == c1 || a == c2) x else y` statements: kotlinc switches on the local, the `else` is the default.
// Covers an Int local in a loop, a Char local, a parameter, a repeated constant and a
// `return` in both branches.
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

fun early(n: Int): Int {
    if (n == 1 || n == 3) return 10
    else return 20
}

fun main() {
    println(ints(8))
    println(chars("abzqxyc"))
    for (c in "abcd") println(param(c))
    println(early(1))
    println(early(2))
}
