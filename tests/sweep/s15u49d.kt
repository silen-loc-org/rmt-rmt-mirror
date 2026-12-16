// Slot and temp shapes of inline calls (row 15u49d): a Nothing-typed runCatching stored in a val, then a later
// inline runCatching; a with-receiver whose result is a platform String.
fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r1 = runCatching<Nothing> { fail("always") }
    println(r1.isFailure)
    println(runCatching { 7 }.getOrNull())
    val r = with(StringBuilder()) { append("a"); toString() }
    println(r)
}
