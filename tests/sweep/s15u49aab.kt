fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r3 = runCatching<Nothing> { fail("always") }
    println(r3.isFailure)
    println(r3.exceptionOrNull()?.message)
    println(listOf(1, 2).filter { it > 1 })
    val r4 = runCatching<Nothing> { fail("again") }
    println(r4.isFailure)
    println(listOf(3).map { it + 1 }.size)
}
