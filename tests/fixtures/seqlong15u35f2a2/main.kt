fun gen(): Sequence<Long> = sequence {
    yield(1L)
    yield(70000000000L)
}

fun main() {
    println(gen().take(5).toList())
}
