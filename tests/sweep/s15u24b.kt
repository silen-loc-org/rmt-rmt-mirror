fun main() {
    val ys = arrayOf(1, 2, 3)
    println(ys.isArrayOf<Int>())
    println(ys.isArrayOf<String>())
    val typed = listOf("x", "y").toTypedArray()
    println(typed.size)
    val words = listOf(1, "a").filterIsInstance<Any>()
    println(words.size)
}
