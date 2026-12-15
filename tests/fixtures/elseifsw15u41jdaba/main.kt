// `if (c == 'a' || c == 'b') x else if (c == 'c') y else z` as a statement: kotlinc merges the whole chain into one
// switch on the local, the final `else` is the default.
fun param(ch: Char): String {
    var out = "none"
    if (ch == 'a' || ch == 'b') out = "ab"
    else if (ch == 'c') out = "c"
    else out = "other"
    return out
}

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

fun early(n: Int): Int {
    if (n == 1 || n == 3) return 10
    else if (n == 7) return 70
    else return 20
}

fun main() {
    for (c in "abcd") println(param(c))
    println(ints(8))
    println(early(1))
    println(early(7))
    println(early(2))
}
