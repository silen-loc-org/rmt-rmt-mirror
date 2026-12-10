fun gen(): Sequence<Int> = sequence {
    val s = "ab"
    yield(1)
    yield(s.length)
}

fun main() {
    println(gen().toList())
}
