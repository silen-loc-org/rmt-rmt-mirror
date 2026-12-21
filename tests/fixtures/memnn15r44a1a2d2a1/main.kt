// `Delegates.notNull()` on class members: a `var` and a `val` (row 15r44a1a2d2a1). A read before the write
// throws the `IllegalStateException` of `notNull`.
import kotlin.properties.Delegates

class Holder {
    var n: Long by Delegates.notNull()
    val s: String by Delegates.notNull()
}

fun main() {
    val h = Holder()
    try {
        println(h.n)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    h.n = 5L
    println(h.n)
    h.n = 9L
    println(h.n + 1L)
    try {
        println(h.s)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
}
