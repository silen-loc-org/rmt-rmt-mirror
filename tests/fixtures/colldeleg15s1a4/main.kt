class C(val d: Collection<String>) : Collection<String> by d {
    fun first2() = "x"
}

fun main() {
    val c = C(listOf("a", "b"))
    println(c.first2())
    println(c.size)
}
