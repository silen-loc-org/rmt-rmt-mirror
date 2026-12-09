fun gen(): Sequence<Int> = sequence {
    yield(-5)
    yield(127)
    yield(70000)
}

fun main() {
    println(gen().take(5).toList())
}
