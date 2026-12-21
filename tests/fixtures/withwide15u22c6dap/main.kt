// A later inline call after a `with` on a `Long` or `Double` argument in the same method (row 15u22c6da):
// the `with` box is freed after the call, so the next call takes the slots kotlinc gives it. Each shape is
// its own function. Fails at HEAD: the next call's marker is one slot high (`istore_2` vs `istore_1`).
fun withThenWith() {
    with(2.5) { }
    with(5) { println(this) }
}

fun withLongThenWith() {
    with(5L) { }
    with(5) { println(this) }
}

fun withThenLet() {
    with(2.5) { }
    5.let { println(it) }
}

fun withThenRun() {
    with(2.5) { }
    5.run { println(this) }
}

fun main() {
    withThenWith()
    withLongThenWith()
    withThenLet()
    withThenRun()
}
