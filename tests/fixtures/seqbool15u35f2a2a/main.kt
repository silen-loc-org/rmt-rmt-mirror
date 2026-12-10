fun gen(): Sequence<Boolean> = sequence {
    yield(true)
    yield(false)
}

fun main() {
    println(gen().toList())
}
