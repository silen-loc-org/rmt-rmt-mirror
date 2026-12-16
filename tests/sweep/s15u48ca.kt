fun main() {
    val ys = arrayOf(1, 2, 3)
    println(ys.isArrayOf<Int>())
    println(ys.isArrayOf<String>())
    println(ys.isArrayOf<Any>())
    val a: Array<Any> = arrayOf("a", 1)
    println(a.isArrayOf<Any>())
    println(a.isArrayOf<String>())
    val flag = ys.isArrayOf<Int>()
    println(if (flag) "yes" else "no")
}
