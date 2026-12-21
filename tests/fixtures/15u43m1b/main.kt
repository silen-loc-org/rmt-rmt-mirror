fun sel(kind: Char, raw: String): Any? {
    val value: Any? = when (kind) {
        's' -> raw.ifEmpty { null }
        'i' -> raw.toIntOrNull()
        else -> null
    }
    return value
}

fun main() {
    println(sel('i', "12"))
    println(sel('s', ""))
}
