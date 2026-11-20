inline fun <reified T> tagged(prefix: String, count: Int): String = prefix + count + T::class.java.name

fun main() {
    println(tagged<String>("x", 2))
    println(tagged<Int>("y", 3))
}
