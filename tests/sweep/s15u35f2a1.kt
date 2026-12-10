// A `sequence { }` in a top-level property's initializer (row 15u35f2a1), with a guarded counter loop.
val top: Sequence<Int> = sequence {
    yield(1)
    yield(2)
}

val evens: Sequence<Int> = sequence {
    var i = 0
    while (true) {
        if (i % 2 == 0) yield(i)
        i++
    }
}

fun main() {
    println(top.toList())
    println(evens.take(4).toList())
}
