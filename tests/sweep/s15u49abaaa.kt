// A null-argument generic call with a throwing lambda, used with an elvis and no expected type (row 15u49abaaa).
fun abort(reason: String): Nothing = throw IllegalStateException("abort: $reason")

fun <T> tryOr(default: T, block: () -> T): T = try {
    block()
} catch (e: IllegalStateException) {
    default
}

fun main() {
    println(tryOr(null) { abort("again") } ?: "none")
    println(tryOr("kept") { abort("second") } ?: "none")
    println(tryOr(null) { "value" } ?: "none")
    val n: Int = (tryOr(null) { abort("int") } ?: "x").length
    println(n)
}
