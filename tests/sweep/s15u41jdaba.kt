// `if (c == k1 || c == k2) x else if (c == k3) y else z` chains on one local: kotlinc merges the chain into one switch.
// Covers an Int and a Char local, a parameter, an else-if with no final else, a chain on two locals (not switched),
// and returns in every branch.
fun ints(n: Int): String {
    var out = ""
    var i = 0
    while (i < n) {
        if (i == 2 || i == 5) out += "[$i]"
        else if (i == 3) out += "three"
        else out += i
        i++
    }
    return out
}

fun chars(s: String): Int {
    var kept = 0
    for (ch in s) {
        if (ch == 'z' || ch == 'q') kept += 100
        else if (ch == 'x') kept += 10
    }
    return kept
}

fun param(ch: Char): String {
    var out = "none"
    if (ch == 'a' || ch == 'b') out = "ab"
    else if (ch == 'c') out = "c"
    else out = "other"
    return out
}

fun early(n: Int): Int {
    if (n == 1 || n == 3) return 10
    else if (n == 7) return 70
    else return 20
}

fun mixed(a: Int, b: Int): String {
    if (a == 1 || a == 2) return "a"
    else if (b == 3) return "b"
    else return "c"
}

fun main() {
    println(ints(8))
    println(chars("abzqxyc"))
    for (c in "abcd") println(param(c))
    println(early(1))
    println(early(7))
    println(early(2))
    println(mixed(2, 0))
    println(mixed(0, 3))
    println(mixed(0, 0))
}
