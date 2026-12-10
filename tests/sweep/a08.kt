// when with subjects and ranges, labeled break and continue, and primitive arrays.
fun grade(score: Int): Char = when (score) {
    in 90..100 -> 'A'
    in 80 until 90 -> 'B'
    in 70 until 80 -> 'C'
    !in 0..100 -> '?'
    else -> 'F'
}

fun classify(c: Char): String = when {
    c.isDigit() -> "digit"
    c in 'a'..'z' || c in 'A'..'Z' -> "letter"
    c == ' ' -> "space"
    else -> "other"
}

fun main() {
    val scores = intArrayOf(95, 83, 71, 40, 101, 90)
    println(scores.map { grade(it) }.joinToString(""))
    println(scores.sum())
    println(scores.max())
    val sorted = scores.sortedArray()
    println(sorted.toList())

    val text = "ab 1?Z"
    for (c in text) print(classify(c).first())
    println()

    val grid = Array(3) { r -> IntArray(4) { c -> r * 4 + c } }
    var found = -1
    search@ for (row in grid) {
        for (v in row) {
            if (v % 5 == 0 && v > 0) {
                found = v
                break@search
            }
        }
    }
    println("found=$found")

    var odds = 0
    outer@ for (r in 0 until 4) {
        for (c in 0 until 4) {
            if (c > r) continue@outer
            if ((r + c) % 2 == 1) continue
            odds += r * c + 1
        }
    }
    println("odds=$odds")

    val bytes = ByteArray(4) { (it * 60).toByte() }
    println(bytes.joinToString())
    val longs = LongArray(3) { 1L shl (it * 20) }
    println(longs.sum())
    val flags = BooleanArray(5) { it % 2 == 0 }
    println(flags.count { it })
    val doubles = DoubleArray(2) { it / 4.0 }
    println(doubles.toList())
    val chars = CharArray(3) { 'a' + it }
    println(String(chars))
    println(chars.joinToString("-"))
    val i = 0
    val kind = when (val v = scores[i]) {
        in 0..50 -> "low $v"
        in 51..99 -> "mid $v"
        else -> "high"
    }
    println(kind)
    println(scores[i + 4].let { if (it > 80) "yes" else "no" })
}
