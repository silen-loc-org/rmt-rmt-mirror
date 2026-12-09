// `Array(n, init)` with a function value that is not a local: a call result is computed once, after the array is
// created and before the loop, into a temporary (kotlinc `invokestatic makeF; astore`), and the loop reads the temporary.
fun makeF(): (Int) -> Int = { it + 1 }

fun boxed(): Int {
    val a = Array(3, makeF())
    return a[2]
}

fun primitive(): Int {
    val b = IntArray(3, makeF())
    return b[1]
}

fun main() {
    println(boxed())
    println(primitive())
}
