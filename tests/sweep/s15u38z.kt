// `error` (inlined, Nothing) as the body of a try whose type is the lambda's result, with a finally.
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
}
