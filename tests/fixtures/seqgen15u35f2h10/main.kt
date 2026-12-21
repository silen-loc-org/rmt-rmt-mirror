fun scaled(list: List<Int>, factor: Int, label: String): Sequence<String> = sequence {
    var count = 0
    for (x in list) {
        count = count + 1
        yield(label + (x * factor))
    }
    yield(label + count)
}

fun main() {
    println(scaled(listOf(1, 2), 3, "v").toList())
}
