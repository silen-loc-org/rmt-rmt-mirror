fun <T> List<T>.second(): T = this[1]
fun main() { println(listOf(4, 5, 6).second() * 2); println(listOf("a", "b").second()) }
