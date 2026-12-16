// `error` (inlined, Nothing) as the body of a try that ends a runCatching lambda: with a finally, and with a catch that throws.
val journal = mutableListOf<String>()

fun main() {
    val nested = runCatching {
        try {
            error("inner")
        } finally {
            journal.add("cleanup")
        }
    }
    println(nested.exceptionOrNull()?.message)
    println(journal.last())
    val caught = runCatching {
        try {
            error("again")
        } catch (e: IllegalStateException) {
            throw e
        }
    }
    println(caught.exceptionOrNull()?.message)
}
