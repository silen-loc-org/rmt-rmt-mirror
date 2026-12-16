// A lambda whose Nothing body takes its result from the expected type of a generic call (row 15u49aba).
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
    val v: Int? = tryOr(null) { abort("typed") }
    println(v)
    val w: String? = tryOr(null) { abort("str") }
    println(w)
    println(keep<Int> { abort("inner") })
    println(keep { "ok" })
    val d: Int = tryOr(-1) { abort("n=${listOf(1, 2).size}") }
    println(d)
}
