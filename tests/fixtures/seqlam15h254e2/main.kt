fun nested() = sequence {
    yieldAll(sequenceOf(10, 20).map { 0 to it })
    yield(9 to 9)
}

fun main() {
    println(nested().toList())
}
