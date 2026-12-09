fun main() {
    val xs: List<Any> = listOf(1, "a", 2.0, "b")
    println(xs.filterIsInstance<String>())
    val ys = arrayOf(1, 2, 3)
    println(ys.filterIsInstance<Int>().size)
    val out = ArrayList<Number>()
    xs.filterIsInstanceTo<Double, ArrayList<Number>>(out)
    println(out)
    val first = xs.filterIsInstance<Int>().firstOrNull()
    println(first)
}
