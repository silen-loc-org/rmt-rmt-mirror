class Holder {
    val List<Int>.total: Int get() = size + 1
    val <T> List<T>.middle: T? get() = if (isEmpty()) null else this[size / 2]
    fun report(xs: List<Int>): String = "${xs.total}/${xs.middle}"
}

fun main() {
    val h = Holder()
    val xs = listOf(5, 6, 7, 8)
    println(with(h) { xs.total })
    println(with(h) { xs.middle })
    println(with(h) { emptyList<String>().middle })
    println(h.report(listOf(1, 2, 3)))
    println(with(h) { ArrayList<String>().apply { add("a") }.middle })
}
