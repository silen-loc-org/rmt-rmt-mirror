fun main() {
    val nested = arrayOf(intArrayOf(1))
    println(nested.isArrayOf<IntArray>())
    println(nested.isArrayOf<Int>())
    println(nested.size)
}
