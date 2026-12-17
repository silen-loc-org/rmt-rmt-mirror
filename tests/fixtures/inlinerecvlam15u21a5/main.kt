// A receiver lambda called in the body of a user inline function that is itself inside a lambda (row 15u21a5).
// The receiver local is named after the enclosing lambda's method and the lambda's ordinal in its body.
inline fun <T, R> withRecv(x: T, block: T.() -> R): R = x.block()

fun main() {
    val run = {
        val r = withRecv("abc") { length + 1 }
        println(r)
    }
    run()
    val again = {
        val m = listOf(1, 2).map { it * 2 }
        val r = withRecv("abc") { length + 1 }
        println(m)
        println(r)
    }
    again()
}
