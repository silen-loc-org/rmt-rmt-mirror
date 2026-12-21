enum class Level { LOW, MID, HIGH }

fun classify(n: Int): String = when (n) {
    0 -> "zero"
    in 1..9 -> "digit"
    in 10..99 -> "tens"
    in -5..-1 -> "small negative"
    !in 100..999 -> "other"
    else -> "hundreds"
}

fun kind(x: Any?): String = when (x) {
    null -> "null"
    is String -> if (x.isEmpty()) "empty string" else "string(${x.length})"
    is Int, is Long -> "integral"
    is Double -> "double ${x.toInt()}"
    !is Float -> "unknown ${x?.let { it::class.simpleName }}"
    else -> "float ${(x as Float).toInt()}"
}

fun pick(c: Char): Any = when (c) {
    'a', 'e', 'i', 'o', 'u' -> c.uppercaseChar()
    in 'a'..'z' -> c.code
    in '0'..'9' -> (c - '0') * 2.5
    else -> listOf(c)
}

fun level(score: Int, bonus: Boolean): Level = when {
    score >= 90 || (bonus && score >= 80) -> Level.HIGH
    score in 50..89 -> Level.MID
    else -> Level.LOW
}

fun grade(score: Double?): String {
    val s = score ?: return "n/a"
    return when {
        s.isNaN() -> "nan"
        s < 0.0 || s > 100.0 -> "invalid"
        s >= 90.0 -> "A"
        s >= 75.0 -> "B"
        else -> "C"
    }
}

fun main() {
    listOf(0, 7, 30, -3, 55, 500, 100, 1000).forEach { println("$it -> ${classify(it)}") }
    listOf<Any?>(null, "", "hey", 3, 4L, 2.9, 1.5f, listOf(1)).forEach { println(kind(it)) }
    println("aXz9".map { pick(it) })
    println(Level.entries.map { level(it.ordinal * 40 + 20, true) })
    println(level(85, false))
    println(level(85, true))
    println(level(10, false).name)
    println(listOf(null, Double.NaN, -1.0, 95.5, 80.0, 101.0).map { grade(it) })

    var total = 0
    for (i in 1..20) {
        total += when (i % 3) {
            0 -> i
            1 -> -1
            else -> 0
        }
    }
    println("total=$total")

    val tag = when (total) {
        in Int.MIN_VALUE..-1 -> "neg"
        0 -> "zero"
        else -> "pos"
    }
    println(tag)
    val lengthy = when (val s = "kotlin") {
        "java" -> 0
        s.reversed() -> -1
        else -> s.length * 2
    }
    println(lengthy)
    val mixed: Any = when (lengthy) {
        12 -> "twelve"
        else -> lengthy
    }
    println(mixed is String)
    println(mixed)
    val letters = "Hi 42!".count { it in 'A'..'Z' || it in 'a'..'z' }
    println(letters)
    println(('a' + 2).toString() + ('z' - 'a'))
    println(9 in 1..10 && 'c' !in 'x'..'z')
}
