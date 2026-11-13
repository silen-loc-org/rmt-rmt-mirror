fun pair(first: String): List<String> = listOf(first, "b")

fun triple(): List<String> = listOf("a", "b", "c")

fun main() {
    println(pair("a"))
    println(triple())
}
