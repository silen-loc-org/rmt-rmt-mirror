// Discarded `when` and `if` branches that are inline calls of lambdas ending in an increment or decrement,
// run on both branches, with and without the value, and a `when` of three cases.
var counter = 0

fun whenPair(n: Int): Int {
    var x = 0
    when (n) { 1 -> run { x++ }; else -> run { x-- } }
    return x
}

fun whenThree(n: Int): Int {
    var x = 10
    when (n) {
        1 -> run { x++ }
        2 -> run { x++ }
        else -> run { x-- }
    }
    return x
}

fun ifPair(b: Boolean): Int {
    var x = 0
    if (b) run { x++ } else run { x-- }
    return x
}

fun ifMulti(b: Boolean): Int {
    var x = 3
    if (b) run { x++ } else run { x-- }
    if (!b) run { x-- } else run { x++ }
    return x
}

fun main() {
    println(whenPair(1))
    println(whenPair(2))
    println(whenThree(1))
    println(whenThree(2))
    println(whenThree(3))
    println(ifPair(true))
    println(ifPair(false))
    println(ifMulti(true))
    println(ifMulti(false))
    counter += 1
    println(counter)
}
