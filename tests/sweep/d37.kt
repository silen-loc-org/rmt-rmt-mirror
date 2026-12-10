// Nothing and Nothing? in generic code: throwing helpers, typed defaults and early returns.
@JvmInline
value class Port(val number: Int)

fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> requireOr(x: T?, reason: String): T = x ?: abort(reason)

fun parsePort(s: String): Port {
    val n = s.toIntOrNull() ?: abort("not a number: $s")
    if (n !in 1..65535) abort("out of range: $n")
    return Port(n)
}

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun findPort(inputs: List<String>): Port? {
    for (s in inputs) {
        val p = tryOr<Port?>(null) { parsePort(s) }
        if (p != null) return p
    }
    return null
}

fun nothingNullable(flag: Boolean): Nothing? = null.takeIf { flag }

fun firstOrNothing(xs: List<Int>): Int = xs.firstOrNull() ?: abort("empty list")

fun lengthOf(x: Any?): Int = when (x) {
    null -> 0
    is String -> x.length
    is List<*> -> x.size
    else -> abort("unsupported ${x::class.simpleName}")
}

fun main() {
    println(parsePort("8080"))
    println(tryOr(Port(0)) { parsePort("70000") })
    println(tryOr(Port(0)) { parsePort("443") })
    println(tryOr<String?>(null) { abort("no") })
    println(findPort(listOf("x", "0", "99999", "8443", "80")))
    println(findPort(listOf("nope")))
    println(requireOr("set", "unused"))
    println(requireOr(Port(9), "unused"))
    println(runCatching { requireOr<Port>(null, "port missing") }.exceptionOrNull()?.message)
    println(runCatching { parsePort("-1") }.exceptionOrNull()?.message)
    println(nothingNullable(false))
    println(nothingNullable(true))
    println(firstOrNothing(listOf(5, 6)))
    println(runCatching { firstOrNothing(emptyList()) }.isFailure)
    println(lengthOf("four"))
    println(lengthOf(listOf(1, 2, 3)))
    println(lengthOf(null))
    println(runCatching { lengthOf(Port(1)) }.exceptionOrNull()?.message)
    val ports = listOf("1", "2").map { parsePort(it) }
    println(ports)
    println(ports.map { it.number }.sum())
    val maybe: Port? = findPort(emptyList())
    println(maybe ?: Port(-1))
    val nullNothing: Nothing? = nothingNullable(false)
    println(nullNothing?.toString() ?: "still null")
    println(listOf(nothingNullable(false), null).size)
    val ok = tryOr(false) { parsePort("22").number == 22 }
    println(ok)
    val values = listOf(tryOr(-1) { firstOrNothing(listOf()) }, tryOr(-1) { firstOrNothing(listOf(7)) })
    println(values)
}
