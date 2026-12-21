// `Delegates.notNull()` in a companion object (row 15r44a1a2d2a1): a `var` and a `val`. The fields live in
// the outer class, read through `access$get...$delegate$cp`.
import kotlin.properties.Delegates

class Outer {
    companion object {
        var n: Long by Delegates.notNull()
        val s: String by Delegates.notNull()
    }
}

fun main() {
    try {
        println(Outer.n)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    Outer.n = 5L
    println(Outer.n)
    try {
        println(Outer.s)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
}
