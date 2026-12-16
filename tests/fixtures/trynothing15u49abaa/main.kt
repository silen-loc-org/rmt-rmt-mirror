// A generic call whose lower bound is a `null` argument and whose lambda always throws, with no expected type (row 15u49abaa).
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    println(tryOr(null) { abort("typed") })
}
