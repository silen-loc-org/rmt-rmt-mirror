fun gen(list: List<Int>): Sequence<Int> = sequence {
    for (x in list) yield(x * 2)
}

fun main() {
    println(gen(listOf(1, 2, 3)).take(5).toList())
}
