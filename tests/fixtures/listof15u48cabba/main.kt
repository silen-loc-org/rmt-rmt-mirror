fun main() {
    println(listOf(arrayOf("x"), arrayOf("y", "z"))[1].joinToString())
    println(listOf(intArrayOf(1), intArrayOf(2, 3))[1].size)
    println(listOf(arrayOf(1), arrayOf(2, 3))[0].size)
}
