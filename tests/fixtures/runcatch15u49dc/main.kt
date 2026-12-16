fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r1 = runCatching<Nothing> { fail("always") }
    println(r1.isFailure)
    println(runCatching { 7 }.getOrNull())
}
