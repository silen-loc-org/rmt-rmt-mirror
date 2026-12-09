fun main() {
    val xs = listOf("bb", "a", "ccc")
    println(xs.groupBy { it.length > 1 })
    println(xs.maxByOrNull { it.length })
    println(5.also { println("side") })
    println(xs.sortedBy { it.length })
}
