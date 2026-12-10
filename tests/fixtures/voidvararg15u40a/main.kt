// `listOf(null, null)` is a `List<Nothing?>`: its vararg array is `java/lang/Void`, as kotlinc writes it.
fun firstNonNull(items: List<Any?>): Any? = items.firstOrNull { it != null }

fun main() {
    val nulls = listOf(null, null)
    println(nulls)
    println(nulls.size)
    println(firstNonNull(listOf(null, null)))
    println(listOf(null))
}
