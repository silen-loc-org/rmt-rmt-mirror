// The line entry of the increment of a counted loop over `0..n`: the body on the loop's line writes no entry after an
// assignment, a body on another line (or a call with an inline expansion) writes one.
fun sameLine(n: Int): Int {
    var t = 0
    for (i in 0..n) t += i
    return t
}

fun sameLineBraces(n: Int): Int {
    var t = 0
    for (i in 0..n) { t += i }
    return t
}

fun bodyOnOwnLine(n: Int): Int {
    var t = 0
    for (i in 0..n) {
        t += i
    }
    return t
}

fun printing(n: Int) {
    for (i in 0..n) print(i)
    println()
}

fun nested(n: Int): Int {
    var t = 0
    for (j in 0..2) for (i in 0..n) t += i
    return t + sameLine(n)
}

fun main() {
    println(sameLine(4))
    println(sameLineBraces(3))
    println(bodyOnOwnLine(5))
    printing(3)
    println(nested(2))
}
