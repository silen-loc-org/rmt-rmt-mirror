fun gen(): Sequence<String> = sequence {
    yield("a")
    yield("bc")
}

fun main() {
    println(gen().take(5).toList())
}
