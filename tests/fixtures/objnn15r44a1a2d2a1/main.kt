// `Delegates.notNull()` in an `object` (row 15r44a1a2d2a1): a `var` and a `val`. The fields are static.
import kotlin.properties.Delegates

object Singleton {
    var n: Long by Delegates.notNull()
    val s: String by Delegates.notNull()
}

fun main() {
    try {
        println(Singleton.n)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    Singleton.n = 5L
    println(Singleton.n)
    try {
        println(Singleton.s)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
}
