// maxOfOrNull / maxByOrNull on a stacked inline-call receiver: the body's locals follow the receiver's frame.
fun pick(words: List<String>, kind: String): Int? =
    words.filter { it > kind }.maxOfOrNull { it.toInt() }

fun longest(words: List<String>): String? =
    words.map { it.trim() }.maxByOrNull { it.length }

fun main() {
    val w = listOf("1", "22", "3", "47")
    println(pick(w, "1"))
    println(pick(w, "9"))
    println(w.map { it.length }.maxOfOrNull { it + 1 })
    println(longest(listOf(" ab ", "cdef", "g")))
    val after = w.filter { it.length > 0 }.maxOfOrNull { it.toInt() } ?: -1
    println(after + 1)
}
