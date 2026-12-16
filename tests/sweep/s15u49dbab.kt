val journal15u49dbab = ArrayList<String>()

fun finallyNothing(tag: Int): Int {
    val r = runCatching { try { throw IllegalStateException("t$tag") } finally { journal15u49dbab.add("f$tag") } }
    println(r.isFailure)
    return tag + 1
}

fun catchNothing(tag: Int): String {
    val r = runCatching { try { throw IllegalStateException("c$tag") } catch (e: IllegalStateException) { throw IllegalArgumentException("x${e.message}") } }
    return r.exceptionOrNull()?.message ?: "none"
}

fun main() {
    println(finallyNothing(1))
    println(finallyNothing(2))
    println(catchNothing(3))
    println(journal15u49dbab)
}
