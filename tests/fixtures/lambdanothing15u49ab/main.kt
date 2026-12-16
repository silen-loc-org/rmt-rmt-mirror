fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    println(tryOr<String?>(null) { abort("no") })
    println(tryOr("fallback") { abort("again") })
}
