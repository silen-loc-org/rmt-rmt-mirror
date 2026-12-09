fun main() {
    val xs = listOf("bb", "a", "ccc")
    println(xs.sortedBy { it.length })
    println(xs.groupBy { it.length > 1 })
    println(xs.maxByOrNull { it.length })
}
