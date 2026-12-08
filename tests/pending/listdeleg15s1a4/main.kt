class L(val d: List<String>) : List<String> by d {
    fun first2() = "x"
}

fun main() {
    val l = L(listOf("a", "b"))
    println(l.first2())
    println(l.size)
}
