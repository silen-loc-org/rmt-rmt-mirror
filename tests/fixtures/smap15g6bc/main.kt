fun early(xs: List<String>): () -> String = { xs.fold("") { a, b -> a + b } }

fun late(s: String): Int = s.let { it.length }

fun main() {
    println(early(listOf("a", "b"))())
    println(late("ab"))
}
