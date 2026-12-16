// A null-argument generic call with a throwing lambda, used with an elvis whose right side is a generic call or a template (row 15u49abaaaa).
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    val n = 3
    println(tryOr(null) { abort("x") } ?: emptyList<String>())
    println(tryOr(null) { abort("y") } ?: "a$n")
}
