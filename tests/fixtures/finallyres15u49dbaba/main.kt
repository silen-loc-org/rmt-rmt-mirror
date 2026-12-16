val journal = ArrayList<String>()

fun probe(tag: Int): Int {
    val r = runCatching { try { throw IllegalStateException("t$tag") } finally { journal.add("f$tag") } }
    return if (r.isFailure) tag + 1 else tag
}

fun main() {
    println(probe(1))
    println(journal)
}
