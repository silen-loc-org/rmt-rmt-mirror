// A receiver lambda parameter called in the body of a user inline function: `f()` and `this.f()` with the
// receiver of the inline function's copy, with or without an `if`. Each call is in its own function.
inline fun String.app(f: String.() -> Unit) {
    f()
}

inline fun String.appIf(cond: Boolean, f: String.() -> Unit) {
    if (cond) f()
}

inline fun String.appThis(f: String.() -> Unit) {
    this.f()
}

inline fun plain(f: () -> Unit) {
    f()
}

fun direct() {
    "abc".app { println(this) }
}

fun conditional() {
    "abc".appIf(true) { println(length) }
}

fun explicitThis() {
    "abc".appThis { println(this) }
}

fun inFoo() {
    "q".app { println(this) }
}

fun twoLambdas() {
    "abc".app { println(this) }
    "def".app { println(length) }
}

fun withoutReceiver() {
    plain { println("n") }
}

fun main() {
    direct()
    conditional()
    explicitThis()
    inFoo()
    twoLambdas()
    withoutReceiver()
}
