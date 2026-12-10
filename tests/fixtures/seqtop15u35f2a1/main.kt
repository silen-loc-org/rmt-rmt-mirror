val top: Sequence<Int> = sequence {
    yield(1)
    yield(2)
}

fun main() {
    println(top.toList())
}
