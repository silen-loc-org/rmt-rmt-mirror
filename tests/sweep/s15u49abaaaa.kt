// Elvis with a generic call on the left (null argument, throwing lambda) and a typed empty call or a template on the right (row 15u49abaaaa).
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    val n = 7
    println(tryOr(null) { abort("x") } ?: emptyList<String>())
    println(tryOr(null) { abort("y") } ?: "a$n")
    println(tryOr(null) { listOf("v") } ?: emptyList<String>())
    println((tryOr(null) { abort("z") } ?: emptyList<Int>()).size)
}
