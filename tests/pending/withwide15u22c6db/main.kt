// `with(x)` on a wide parameter or local, followed by another inline call in the same method (row 15u22c6db):
// the copy keeps its two slots after the call, so the next receiver is one slot further than kotlinc's
// (`istore 4` vs `istore_2`). Fails at HEAD.
fun paramThenWith(x: Double) {
    with(x) { }
    with(5) { println(this) }
}

fun localThenWith() {
    val y = 3
    with(2.5) { }
    with(y) { println(this) }
}

fun main() {
    paramThenWith(1.5)
    localThenWith()
}
