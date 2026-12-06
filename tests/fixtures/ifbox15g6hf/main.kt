fun lengths(items: List<String?>): List<Int> =
    items.mapNotNull { if (it == null) null else it.length }

fun main() {
    println(lengths(listOf("a", null, "abc")))
}
