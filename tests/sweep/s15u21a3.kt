// A receiver lambda parameter called in the body of a user inline function, with and without an `if`.
inline fun String.app(f: String.() -> Unit) {
    f()
}

inline fun String.appIf(cond: Boolean, f: String.() -> Unit) {
    if (cond) f()
}

fun main() {
    "abc".app { println(this) }
    "abc".appIf(true) { println(length) }
    "def".appIf(false) { println(this) }
    "xyz".app { println(this + "!") }
}
