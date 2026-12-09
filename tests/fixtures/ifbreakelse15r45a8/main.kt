// `if (cond) break else stmt` in a `for` body: kotlinc jumps on the negated comparison to the loop end.
// The body is a block, or the `if` itself (no braces, then the line label of the `break` is dropped).
fun breakElseRange(n: Int): Int {
    var t = 0
    for (i in 0..n) {
        if (i == 3) break else t += i
    }
    return t
}

fun breakElseUntil(n: Int): Int {
    var t = 0
    for (i in 0 until n) {
        if (i > 4) break else t += i
    }
    return t
}

fun breakElseList(xs: List<Int>): Int {
    var t = 0
    for (x in xs) {
        if (x < 0) break else t += x
    }
    return t
}

fun breakElseBare(n: Int) {
    for (i in 0..n) if (i == 3) break else println(i)
}

fun breakElseBareList(xs: List<Int>) {
    for (x in xs) if (x < 0) break else println(x)
}

fun continueElseBare(n: Int) {
    for (i in 0..n) if (i == 3) continue else println(i)
}

fun breakElseWhile(n: Int) {
    var i = 0
    while (i < n) if (i == 3) break else println(i++)
}

fun main() {
    println(breakElseRange(10))
    println(breakElseUntil(10))
    println(breakElseList(listOf(1, 2, -1, 5)))
    breakElseBare(5)
    breakElseBareList(listOf(1, -1))
    continueElseBare(4)
    breakElseWhile(5)
}
