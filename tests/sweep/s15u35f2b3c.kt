// Sequences: an inlined `none` over `from until n` with a lambda that reads the `var` (row 15u35f2b3c).
fun odd(): Sequence<Int> = sequence {
    var n = 2
    while (true) {
        if ((3 until n).none { n % it == 0 }) yield(n)
        n++
    }
}

fun main() {
    println(odd().take(6).toList())
}
