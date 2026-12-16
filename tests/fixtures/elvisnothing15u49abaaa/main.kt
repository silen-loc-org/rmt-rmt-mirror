// A generic call with a null argument and a throwing lambda, used with an elvis: the elvis fixes T to String? (row 15u49abaaa).
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    println(tryOr(null) { abort("again") } ?: "none")
}
