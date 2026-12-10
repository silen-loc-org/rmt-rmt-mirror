fun gen(): Sequence<Int> = sequence { yieldAll(1..3) }

fun main() {
    println(gen().toList())
}
