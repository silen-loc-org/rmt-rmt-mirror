fun withIndex(list: List<String>) {
    for ((i, x) in list.withIndex()) print(x)
}

fun main() {
    withIndex(listOf("a", "b"))
}
