fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r1 = runCatching<Nothing> { fail("always") }
    if (r1.isFailure) println("f")
    println(runCatching { 7 }.getOrNull())
    println(runCatching<Nothing> { fail("again") }.isFailure)
}
