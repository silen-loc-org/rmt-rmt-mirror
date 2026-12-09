fun triples(list: List<Int>): Sequence<Int> = sequence {
    for (x in list) yield(x * 3)
}

fun main() {
    println(triples(listOf(1, 2, 3, 4)).take(3).toList())
    println(triples(listOf()).toList())
}
