fun gen(): Sequence<Int> = sequence {
    yield(1)
    yieldAll(listOf(2, 3))
    yield(4)
}

fun main() {
    println(gen().toList())
}
