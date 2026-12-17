// A receiver lambda called in a user inline body that is itself inside a lambda (row 15u21a5), with a `map`
// lambda before it, an `if` around the call, a capture, and a second lambda level.
inline fun <T, R> withRecv(x: T, block: T.() -> R): R = x.block()

inline fun <T> T.applyIf(cond: Boolean, f: T.() -> Unit) {
    if (cond) f()
}

fun main() {
    val first = {
        val r = withRecv("abc") { length + 1 }
        println(r)
    }
    first()
    val tag = "t"
    val second = {
        val m = listOf(1, 2).map { it * 2 }
        val r = withRecv("abcd") { this.length * 10 }
        println("$tag $m $r")
        "xy".applyIf(m.size == 2) { println(this) }
        val nested = {
            withRecv("q") { this + "!" }
        }
        println(nested())
    }
    second()
}
