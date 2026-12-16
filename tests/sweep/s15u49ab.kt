// Lambdas whose value is a call of a function returning Nothing, passed to generic functions.
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun <T> keep(block: () -> T): T? = try {
    block()
} catch (e: IllegalStateException) {
    null
}

fun main() {
    println(tryOr<String?>(null) { abort("no") })
    println(tryOr("fallback") { abort("again") })
    println(tryOr(7) { if (1 > 2) 3 else 4 })
    println(keep<Int> { abort("inner") })
    println(keep { "ok" })
    val v: Int? = tryOr(null) { abort("typed") }
    println(v)
    println(tryOr(-1) { abort("n=${listOf(1, 2).size}") })
}
