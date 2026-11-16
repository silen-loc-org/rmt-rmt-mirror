private val names = listOf("a", "b")
val total = names.size + 1
val label: String? = null
val ids: List<String> = listOf("x", "y", "z")

fun count(): Int = names.size + total

fun pick(): Int {
    val f = { ids.size + total }
    return f()
}

fun main() {
    println(count())
    println(pick())
    println(label)
}
