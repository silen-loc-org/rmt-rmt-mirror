// `runCatching` lambdas whose last expression is a try that ends in a `Nothing` call: with a finally, and with a catch that throws.
val journal = mutableListOf<String>()

fun fail(code: Int): Nothing = throw IllegalArgumentException("code $code")

fun main() {
    val a = runCatching {
        try {
            error("inner")
        } finally {
            journal.add("a")
        }
    }
    println(a.exceptionOrNull()?.message)
    val b = runCatching {
        try {
            error("b")
        } catch (e: IllegalStateException) {
            throw IllegalStateException("wrapped ${e.message}")
        }
    }
    println(b.exceptionOrNull()?.message)
    val c = runCatching {
        try {
            error("c")
        } finally {
            journal.add("c")
        }
    }
    println(c.isFailure)
    println(journal)
}
