fun mixed(): Sequence<Int> = sequence {
    yield(1)
    yieldAll(listOf(2, 3))
    yieldAll(sequenceOf(4, 5))
    yieldAll(1..2)
    yield(6)
}

fun flat(): Sequence<Int> = sequence { yieldAll(listOf(7, 8, 9)) }

fun main() {
    println(mixed().toList())
    println(flat().toList())
}
