// runCatching over a body that ends with a call of a function returning Nothing: the try's end is dead, and the
// handler gets the failure. A block body and an expression body, with a Nothing type argument and with Int.
fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun main() {
    val r1 = runCatching<Nothing> { fail("always") }
    println(r1.isFailure)
    println(r1.exceptionOrNull()?.message)
    val r2 = runCatching<Int> { fail("int") }
    println(r2.isSuccess)
    println(r2.exceptionOrNull()?.message)
    val r3 = runCatching<Nothing> {
        println("before")
        fail("block")
    }
    println(r3.exceptionOrNull()?.message)
    println(runCatching { 7 }.getOrNull())
}
