fun gen(): Sequence<Int> = sequence { yield(0); yieldAll(sequenceOf(1, 2)) }

fun main() {
    println(gen().toList())
}
