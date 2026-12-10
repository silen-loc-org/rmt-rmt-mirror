// `Nothing` branches of `if` and `when` values: an inlined `error(..)`, `throw`, `TODO()`, in a val, a
// return, a lambda's result and an argument. Each branch that returns joins with the other's type.
fun grade(score: Int): Int {
    val checked = if (score > 100) error("bad score $score") else score
    return checked
}

fun scaled(score: Int): Int = if (score < 0) throw IllegalArgumentException("neg") else score * 3

fun ratios(xs: List<Int>): List<Int> = xs.map { if (it > 20) error("too big: $it") else it + 1 }

fun label(n: Int): String = "n=" + (if (n < 0) TODO() else n.toString())

fun bucket(n: Int): String {
    val b = when {
        n > 50 -> error("huge $n")
        n > 10 -> "mid"
        else -> "low"
    }
    return b
}

fun pickOrFail(n: Int): Long = when (n) {
    1 -> 10L
    2 -> throw IllegalStateException("two")
    else -> n.toLong() * 2
}

fun main() {
    println(grade(7))
    println(scaled(4))
    println(ratios(listOf(1, 2, 3)))
    println(label(5))
    println(bucket(30))
    println(pickOrFail(3))
    val caught = runCatching { grade(500) }
    println(caught.isFailure)
    println(runCatching { label(-1) }.exceptionOrNull() is NotImplementedError)
}
