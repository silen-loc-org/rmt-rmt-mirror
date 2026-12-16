fun fail(code: Int): Nothing = throw IllegalArgumentException("c$code")
fun main() {
    val r = runCatching { try { fail(7) } catch (e: IllegalArgumentException) { throw IllegalStateException(e.message) } }
    println(r.exceptionOrNull()?.message)
}
