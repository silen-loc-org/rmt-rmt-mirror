// `error` (inlined, Nothing) as the body of a try that is the result of an inlined `run` lambda, with a finally;
// the finally's exception and the outer catch share a slot.
val journal = mutableListOf<String>()

fun main() {
    try {
        val v: Int = run {
            try {
                error("inner")
            } finally {
                journal.add("cleanup")
            }
        }
        println(v)
    } catch (e: IllegalStateException) {
        println(e.message)
    }
    println(journal.last())
}
