fun g(): Array<Array<String>> = arrayOf(arrayOf("c", "d"))

fun main() {
    val x = arrayOf(arrayOf("a"))
    println(x.toList().size)
    println(arrayOf(arrayOf("a"), arrayOf("b")).toList().size)
    println(g().toList().map { it.joinToString("+") })
    val y = arrayOf(intArrayOf(1, 2), intArrayOf(3))
    println(y.toList().map { it.sum() })
    println(arrayOf(intArrayOf(4)).toList().size)
}
