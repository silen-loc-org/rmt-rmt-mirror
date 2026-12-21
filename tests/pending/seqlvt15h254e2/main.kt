fun nested() = sequence {
    yieldAll(listOf(1, 2).map { it to it })
    yieldAll(sequenceOf(10, 20).map { 0 to it })
    for (i in 0..2) { val v = if (i % 2 == 0) i * 100 else -i; yield(i to v) }
}

fun main() {
    println(nested().toList())
}
