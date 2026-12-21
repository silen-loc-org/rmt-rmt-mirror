fun parts(xs: List<Int>): Sequence<Int> = sequence {
    yield(0)
    yieldAll(xs)
    yield(9)
}

fun longs(): Sequence<Long> = sequence {
    yieldAll(listOf(1L, 2L))
    yield(3L)
}

fun main() {
    println(parts(listOf(4, 5)).toList())
    println(longs().toList())
}
