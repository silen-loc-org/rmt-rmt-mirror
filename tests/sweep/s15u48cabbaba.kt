fun main() {
    println(arrayOf(arrayOf("a", "b"), arrayOf("c")).joinToString { it.joinToString() })
    val f: (Array<Int>) -> Int = { it.size }
    println(f(arrayOf(1, 2, 3)))
    println(listOf(arrayOf("x", "y")).map { it.joinToString("+") })
}
