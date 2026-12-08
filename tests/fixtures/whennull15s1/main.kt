class Box<T>(val items: List<T>)

fun <T : Any> pick(get: (String) -> Box<T>?, fallback: List<T>): T {
    val selected = when (val box = get("x")) {
        null -> fallback.first()
        else -> box.items.first()
    }
    return selected
}

fun plain(s: String?): Int = when (s) {
    null -> 0
    else -> s.length
}

fun main() {
    println(pick({ Box(listOf(it)) }, listOf("y")))
    println(plain(null))
}
