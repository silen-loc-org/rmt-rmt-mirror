class Meter(val total: Int)

fun named(scores: IntArray, i: Int): String = when (val v = scores[i]) {
    in 0..50 -> "low $v"
    in 51..99 -> "mid $v"
    else -> "high"
}

fun property(m: Meter): String = when (m.total) {
    in 0 until 360 -> "night"
    in 360 until 720 -> "morning"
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
    println(property(Meter(400)))
    println(property(Meter(100)))
    for (i in 0..2) println(unnamed(scores, i))
}
