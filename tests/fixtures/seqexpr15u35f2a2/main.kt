fun gen(): Sequence<Int> = sequence {
    yield(1 + 2)
    yield(2 * 3 + 1)
}

fun main() {
    println(gen().take(5).toList())
}
