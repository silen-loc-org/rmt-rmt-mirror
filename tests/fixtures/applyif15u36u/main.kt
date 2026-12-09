// A generic receiver of a user inline function (`fun <T> T.applyIf`) with a receiver lambda called in its body
// (row 15u21a4: the copy's receiver local is declared with the caller's class, kotlinc uses the erasure).
inline fun <T> T.applyIf(cond: Boolean, f: T.() -> Unit): T {
    if (cond) f()
    return this
}

fun main() {
    println(listOf(1, 2).applyIf(true) { println(size) }.size)
}
