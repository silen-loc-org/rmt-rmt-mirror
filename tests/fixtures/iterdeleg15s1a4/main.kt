class Words(val d: Iterator<String>) : Iterator<String> by d {
    fun next2() = "x"
}

fun main() {
    val w = Words(listOf("a", "b").iterator())
    println(w.next2())
    println(w.hasNext())
}
