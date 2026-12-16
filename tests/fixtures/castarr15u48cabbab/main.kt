fun g(): Array<Array<String>> = arrayOf(arrayOf("c"))

fun main() {
    val x = arrayOf(arrayOf("a"))
    println(x.toList().size)
    println(arrayOf(arrayOf("a"), arrayOf("b")).toList().size)
    println(g().toList().size)
    val y = arrayOf(intArrayOf(1, 2))
    println(y.toList().size)
}
