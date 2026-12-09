fun words(): Sequence<String> = sequence {
    yield("x")
    yield("y" + "z")
    yield("")
}

fun longs(): Sequence<Long> = sequence {
    yield(-1L)
    yield(0L)
    yield(9000000000L)
}

fun sums(): Sequence<Int> = sequence {
    yield(2 * 5 - 1)
    yield(-(4 + 4))
}

fun main() {
    println(words().toList())
    println(longs().toList())
    println(sums().toList())
}
