// A callable reference to println passed to forEach, in a function and in a branch of a when.
fun show(xs: List<String>) {
    xs.forEach(::println)
}

fun main() {
    val xs = listOf("a", "b")
    xs.forEach(::println)
    show(xs)
    when (xs.size) {
        2 -> xs.forEach(::println)
        else -> println("other")
    }
}
