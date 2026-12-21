// Shapes after a `with` on a `Long` or `Double` argument that kotlinc lays out as rmt does (row 15u22c6da).
// The shapes that differ are in tests/pending/withwide15u22c6da.
fun withThenLocal() {
    with(2.5) { }
    val y = 3
    println(y)
}

fun valueThenPrint() {
    val w = with(2.5) { }
    println(w)
}

fun main() {
    withThenLocal()
    valueThenPrint()
}
