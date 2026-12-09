// `when` in all its shapes: with subject and ranges, subject-less, `is` checks, and as expression.
fun grade(score: Int): Char = when (score) {
    in 90..100 -> 'A'
    in 80 until 90 -> 'B'
    in 70..79 -> 'C'
    else -> if (score < 0) '?' else 'F'
}

fun kind(x: Any?): String = when (x) {
    is Int -> if (x > 0) "positive int" else "int"
    is Long -> "long $x"
    is String -> when {
        x.isEmpty() -> "empty string"
        x.length > 5 -> "long string"
        else -> "string"
    }
    is List<*> -> "list of ${x.size}"
    null -> "null"
    else -> "other"
}

fun bucket(v: Long): String = when (v) {
    0L -> "zero"
    1L, 2L, 3L -> "small"
    in 4L..100L -> "medium"
    else -> "large"
}

fun weekday(day: Int): String {
    val label = when (day % 7) {
        0 -> "sun"
        6 -> "sat"
        else -> "weekday"
    }
    return label.uppercase()
}

fun main() {
    println(listOf(95, 85, 72, 10, -3).map { grade(it) })
    println(listOf(5, -5, "", "abcdefg", "ab", listOf(1, 2), null, 2.5, 8L).map { kind(it) })
    println(listOf(0L, 2L, 50L, 1000L).map { bucket(it) })
    println((0..8).map { weekday(it) })
    val t = 12
    val msg = when {
        t < 0 -> "freezing"
        t < 15 -> "cool"
        else -> "warm"
    }
    println(msg)
    val pair = Pair(3, "x")
    val res = when (pair.first) {
        1, 2 -> "low"
        3 -> "three " + pair.second
        else -> "unknown"
    }
    println(res)
    var k = 0
    val changed = when (val probe = k + 5) {
        5 -> { k = probe * 2; true }
        else -> false
    }
    println("$changed $k")
    val c = 'm'
    println(when (c) { in 'a'..'l' -> "first half"; else -> "second half" })
}
