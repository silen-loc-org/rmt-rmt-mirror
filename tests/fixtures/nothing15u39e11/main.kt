fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun parsePort(s: String): Int {
    val n = s.toIntOrNull() ?: abort("not a number: $s")
    if (n !in 1..65535) abort("out of range: $n")
    return n
}

fun lengthOf(x: Any?): Int = when (x) {
    null -> 0
    is String -> x.length
    is List<*> -> x.size
    else -> abort("unsupported ${x::class.simpleName}")
}

fun main() {
    println(parsePort("8080"))
    println(lengthOf("four"))
    println(lengthOf(listOf(1, 2, 3)))
    println(lengthOf(null))
}
