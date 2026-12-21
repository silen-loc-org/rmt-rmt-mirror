fun gen(limit: Int): Sequence<Int> = sequence {
    for (i in 1..limit) yield(i)
}

fun main() {
    println(gen(3).toList())
}
