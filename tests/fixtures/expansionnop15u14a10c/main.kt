fun main() {
    val xs: List<Any> = listOf(1, "a", 2.0, "b")
    println(xs.filterIsInstance<String>())
}

fun size(xs: List<Any>) {
    println(xs.filterIsInstance<String>().size)
}

fun bound(xs: List<Any>) {
    val r = xs.filterIsInstance<String>()
    println(r)
}
