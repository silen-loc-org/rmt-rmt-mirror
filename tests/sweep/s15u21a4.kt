// A receiver lambda called in the body of a user inline function with a type-parameter receiver (row 15u21a4):
// the copy's receiver is erased, the lambda's receiver is the caller's class; `this.f()`, an `if` in the lambda.
inline fun <T> T.applyIf(cond: Boolean, f: T.() -> Unit): T {
    if (cond) f()
    return this
}

inline fun <T> T.applyBoth(f: T.() -> Unit): T {
    this.f()
    f()
    return this
}

fun <T> generic(x: T, c: Boolean): T = x.applyIf(c) { println(this) }

fun main() {
    println(generic("a", true))
    println(listOf(1).applyIf(true) { if (size > 0) println("big $size") else println("small") }.size)
    println(5.applyIf(true) { println(this + 1) })
    println(listOf(4, 5).applyIf(false) { println(size) }.size)
    println(listOf("x", "y").applyBoth { println(joinToString("+")) }.size)
    println("q".applyBoth { println(length) }.length)
}
