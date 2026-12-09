// `n++` as the body of an `if` statement is an `iinc` (kotlinc does not load and pop the old value), in a function and
// in a `for` body. Measured: byte-identical (row 15u2a).
fun f(c: Char): Int {
    var n = 0
    if (c == 'l') n++
    return n
}

fun g(s: String): Int {
    var n = 0
    for (c in s) {
        if (c == 'l') n++
    }
    return n
}

fun main() {
    println(f('l'))
    println(g("hello"))
}
