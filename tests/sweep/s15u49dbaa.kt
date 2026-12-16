// Try blocks whose body or handler ends in a non-inline Nothing call (a call that throws KotlinNothingValueException).
fun fail(code: Int): Nothing = throw IllegalArgumentException("c$code")

fun blockTail(code: Int): Int {
    val x = try { fail(code) } catch (e: IllegalArgumentException) { 3 }
    return x + 1
}

fun statementTry(code: Int) {
    try {
        println("body $code")
        fail(code)
    } catch (e: IllegalArgumentException) {
        println("caught ${e.message}")
    }
}

fun main() {
    val r = runCatching { try { fail(7) } catch (e: IllegalArgumentException) { throw IllegalStateException(e.message) } }
    println(r.exceptionOrNull()?.message)
    println(blockTail(4))
    statementTry(5)
    val s = runCatching { try { fail(8) } catch (e: IllegalArgumentException) { fail(9) } }
    println(s.exceptionOrNull()?.message)
}
