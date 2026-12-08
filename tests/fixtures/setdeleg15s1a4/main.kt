class S(val d: Set<String>) : Set<String> by d {
    fun first2() = "x"
}

fun main() {
    val s = S(setOf("a", "b"))
    println(s.first2())
    println(s.size)
}
