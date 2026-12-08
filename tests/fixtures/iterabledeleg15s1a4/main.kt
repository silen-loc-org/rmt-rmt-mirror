class I(val d: Iterable<String>) : Iterable<String> by d {
    fun first2() = "x"
}

fun main() {
    val i = I(listOf("a", "b"))
    println(i.first2())
    println(i.iterator().hasNext())
}
