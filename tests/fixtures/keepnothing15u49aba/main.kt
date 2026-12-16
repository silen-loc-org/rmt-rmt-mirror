// Lambda whose body is a Nothing call, passed to a generic function: the result variable is fixed from the
// expected type of the call (`Int?`), not from the `Nothing?` lower bound of a `null` argument.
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
    println(keep<Int> { abort("inner") })
    println(keep { "ok" })
    val v: Int? = tryOr(null) { abort("typed") }
    println(v)
}
