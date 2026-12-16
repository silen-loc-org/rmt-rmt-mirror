// A `runCatching<Nothing>` val (its body ends in a call returning Nothing) followed by a later branch and a later
// inline call on a call's result (`runCatching { 7 }.getOrNull()`). kotlinc stores the result straight into the val's
// slot; the probe checks that the values are right either way.
fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r1 = runCatching<Nothing> { fail("always") }
    println(r1.isFailure)
    if (r1.isFailure) println("failed")
    println(runCatching { 7 }.getOrNull())
    val r2 = runCatching<Nothing> { fail("second") }
    println(r2.exceptionOrNull()?.message)
    println(r1.exceptionOrNull()?.message)
}
