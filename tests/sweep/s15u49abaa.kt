// A null argument with a lambda that always throws, and no expected type: the call fixes to the declared bound (row 15u49abaa).
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    println(tryOr(null) { abort("typed") })
    val v: Int? = tryOr(null) { abort("int") }
    println(v)
    println(tryOr("fallback") { abort("str") })
}
