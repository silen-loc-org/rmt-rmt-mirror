fun band(x: Int): String = when (x) {
    1, 2 -> "low"
    in 3..5 -> "mid"
    !in 6..9 -> "outside"
    else -> "high"
}

fun inList(x: Int): String = when (x) {
    in listOf(10, 20) -> "listed"
    else -> "not listed"
}

fun mixed(x: Any): String = when (x) {
    1 -> "one"
    is String -> "text $x"
    else -> "other"
}

fun main() {
    for (v in listOf(1, 4, 7, 12)) println(band(v))
    println(inList(20))
    println(inList(3))
    println(mixed(1))
    println(mixed("q"))
    println(mixed(2.0))
}
