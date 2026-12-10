// Range conditions on an `Int` subject that is not a local: a named `val`, a property and an expression, with `until`.
class Meter(val total: Int)

fun named(scores: IntArray, i: Int): String = when (val v = scores[i]) {
    in 0..50 -> "low $v"
    in 51..99 -> "mid $v"
    else -> "high"
}

fun period(m: Meter): String = when (m.total) {
    in 0 until 6 * 60 -> "night"
    in 6 * 60 until 12 * 60 -> "morning"
    else -> "evening"
}

fun unnamed(scores: IntArray, i: Int): String = when (scores[i]) {
    in 0..50 -> "low"
    in 51..99 -> "mid"
    else -> "high"
}

fun main() {
    val scores = intArrayOf(95, 40, 101)
    for (i in 0..2) println(named(scores, i))
    for (i in 0..2) println(unnamed(scores, i))
    println(period(Meter(400)))
    println(period(Meter(100)))
    println(period(Meter(900)))
}
