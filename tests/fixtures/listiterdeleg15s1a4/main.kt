class LI(val d: ListIterator<String>) : ListIterator<String> by d {
    fun first2() = "x"
}

fun main() {
    val li = LI(listOf("a", "b").listIterator())
    println(li.first2())
    println(li.hasNext())
}
