fun show(xs: List<String>) {
    xs.forEach(::println)
}

fun main() {
    val xs = listOf("a", "b")
    xs.forEach(::println)
    show(xs)
}
