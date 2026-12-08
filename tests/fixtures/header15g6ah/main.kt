fun <T> map(v: T): List<T> = listOf(v)

val LINK = map(mapOf("a" to "b"))

fun main() {
    println(LINK)
}
