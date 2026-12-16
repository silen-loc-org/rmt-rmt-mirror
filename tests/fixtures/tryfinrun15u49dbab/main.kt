val journal = ArrayList<String>()

fun finallyShape() {
    val r = runCatching { try { throw IllegalStateException("t") } finally { journal.add("cleanup") } }
    println(r.isFailure)
}

fun catchShape() {
    val r = runCatching { try { throw IllegalStateException("t") } catch (e: IllegalStateException) { throw IllegalArgumentException("c") } }
    println(r.isFailure)
}

fun main() {
    finallyShape()
    catchShape()
    println(journal)
}
