fun main() {
    println(listOf(*arrayOf("x", "y")).size)
    println(setOf(*arrayOf("x", "y")).size)
    println(mutableListOf(*arrayOf("x", "y")).size)
    println(arrayListOf(*arrayOf("x", "y")).size)
    println(maxOf(3, 9))
    println(listOf(*arrayOf(arrayOf("a"), arrayOf("b", "c"))).size)
}
