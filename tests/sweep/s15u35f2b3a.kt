// A guarded counter loop: `if (i % k == 0) yield(i)` in a `while (true)` (row 15u35f2b3a).
fun multiples(): Sequence<Int> = sequence {
    var i = 1
    while (true) {
        if (i % 3 == 0) yield(i)
        i++
    }
}

fun main() {
    println(multiples().take(4).toList())
}
