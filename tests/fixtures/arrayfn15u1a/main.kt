// `Array(n, init)` and `IntArray(n, init)` with an init that is a function reference or a function value, not a
// lambda literal: kotlinc inlines the constructor loop and calls the function directly (a reference to a top-level
// function), or calls `invoke` on the value (`Function1`), with the boxed index.
fun sq(i: Int): Int = i * i

fun label(i: Int): String = "n$i"

fun direct(): Int {
    val a = Array(3, ::sq)
    return a[2]
}

fun names(): String {
    val a = Array(2, ::label)
    return a[1]
}

fun viaValue(): Int {
    val f: (Int) -> Int = { it + 1 }
    val b = IntArray(3, f)
    return b[2]
}

fun boxedValue(): Int {
    val f: (Int) -> Int = { it * 3 }
    val a = Array(3, f)
    return a[1]
}

fun param(f: (Int) -> Long): Long {
    val l = LongArray(2, f)
    return l[1]
}

fun main() {
    println(direct())
    println(names())
    println(viaValue())
    println(boxedValue())
    println(param { it.toLong() * 4L })
}
