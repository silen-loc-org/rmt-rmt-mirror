val journal15u49dbaba = ArrayList<String>()

fun finallyResult(tag: Int): Int {
    val r = runCatching { try { throw IllegalStateException("t$tag") } finally { journal15u49dbaba.add("f$tag") } }
    return if (r.isFailure) tag + 1 else tag
}

fun finallyValue(tag: Int): String {
    val r = runCatching { try { throw IllegalStateException("v$tag") } finally { journal15u49dbaba.add("g$tag") } }
    return r.exceptionOrNull()?.message ?: "none"
}

fun main() {
    println(finallyResult(1))
    println(finallyResult(2))
    println(finallyValue(3))
    println(journal15u49dbaba)
}
