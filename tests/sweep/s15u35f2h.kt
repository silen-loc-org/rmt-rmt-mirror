// Row 15u35f2h: the suspend lambda shapes of the general lowering (refused until it lands): a while loop with
// two locals and a guarded yield, a captured Int in a loop condition, a for over a captured range end.
fun evens(): Sequence<Int> = sequence {
    var a = 0
    var b = 1
    while (a < 10) {
        if (a % 2 == 0) yield(a)
        val t = a + b
        a = b
        b = t
    }
}

fun upTo(n: Int): Sequence<Int> = sequence {
    var i = 0
    while (i < n) {
        yield(i)
        i++
    }
}

fun range(limit: Int): Sequence<Int> = sequence {
    for (i in 1..limit) yield(i)
}

fun main() {
    println(evens().toList())
    println(upTo(4).toList())
    println(range(3).toList())
}
