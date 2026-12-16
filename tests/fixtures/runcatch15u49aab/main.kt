fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r3 = runCatching<Nothing> { fail("always") }
    println(r3.isFailure)
    println(listOf(1, 2).filter { it > 1 })
}
