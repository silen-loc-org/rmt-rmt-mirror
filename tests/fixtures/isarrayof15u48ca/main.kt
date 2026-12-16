fun main() {
    val ys = arrayOf(1, 2, 3)
    println(ys.isArrayOf<Int>())
    println(ys.isArrayOf<String>())
    val typed = listOf("x", "y").toTypedArray()
    println(typed.size)
    println(typed.isArrayOf<String>())
    println(typed.isArrayOf<Any>())
}
