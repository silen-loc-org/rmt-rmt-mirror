// Sequences: a `var` read by the lambda of `run` in a suspend body is a `Ref.IntRef` cell (row 15u35f2b3b).
fun multiples(): Sequence<Int> = sequence {
    var n = 3
    while (true) {
        if (run { n % 3 == 0 }) yield(n)
        n++
    }
}

fun main() {
    println(multiples().take(4).toList())
}
