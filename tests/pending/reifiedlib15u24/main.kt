fun main() {
    val xs: List<Any> = listOf(1, "a", 2.0, "b")
    println(xs.filterIsInstance<String>())
    val ys = arrayOf(1, 2, 3)
    println(ys.filterIsInstance<Int>())
    val out = ArrayList<Number>()
    xs.filterIsInstanceTo<Double, ArrayList<Number>>(out)
    println(out)
    println(ys.isArrayOf<String>())
    val typed = listOf("x", "y").toTypedArray()
    println(typed.size)
}
