fun gen(): Sequence<Double> = sequence {
    yield(1.5)
    yield(2.0)
}

fun main() {
    println(gen().toList())
}
