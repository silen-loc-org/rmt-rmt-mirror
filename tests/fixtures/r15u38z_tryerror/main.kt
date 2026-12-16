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
