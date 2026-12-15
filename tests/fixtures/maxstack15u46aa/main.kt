fun f1(words: List<String>, kind: String): Int? =
    words.filter { it > kind }.maxOfOrNull { it.toInt() }

fun f2(words: List<String>): Int? = words.maxOfOrNull { it.toInt() }

fun f3(words: List<Long>): Int? = (words as Iterable<Long>).maxOfOrNull { it.toInt() }

fun f4(words: List<String>): Int? = words.map { it.length }.maxOfOrNull { it + 1 }

fun main() {
    val w = listOf("1", "22", "3")
    println(f1(w, "1"))
    println(f2(w))
    println(f4(w))
}
