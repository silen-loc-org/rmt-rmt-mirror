// `Delegates.notNull()` on top-level properties: a `var`, a `val`, an extension `var` and an extension `val`
// (row 15r44a1a2d2a). A read before the write throws the `IllegalStateException` of `notNull`.
import kotlin.properties.Delegates

var big: Long by Delegates.notNull()
var Long.wide: Long by Delegates.notNull()
val top: String by Delegates.notNull()
val Long.tag: String by Delegates.notNull()
var nn: Int by Delegates.notNull()

fun main() {
    try {
        println(big)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    big = 5L
    println(big)
    big = 9L
    println(big + 1L)
    try {
        println(6L.wide)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    5L.wide = 7L
    println(5L.wide)
    try {
        println(top)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    try {
        println(4L.tag)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    nn = 3
    println(nn)
}
