fun main() {
    val nested = arrayOf(intArrayOf(1), intArrayOf(2, 3))
    println(nested.isArrayOf<IntArray>())
    println(nested.isArrayOf<Int>())
    println(nested.isArrayOf<Array<Int>>())
    println(nested.size)
    val flag = nested.isArrayOf<IntArray>()
    println(if (flag) "yes" else "no")
}
