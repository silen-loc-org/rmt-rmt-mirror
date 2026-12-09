fun gen(): Sequence<Int> = sequence {
    yield(1)
    yield(2)
}

fun main() {
    println(gen().take(5).toList())
}
