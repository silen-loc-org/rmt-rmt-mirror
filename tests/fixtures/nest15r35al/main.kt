inline fun <reified T> named(prefix: String?): String = prefix ?: error("missing ${T::class.java.name}")

fun main() {
    println(named<String>("ok"))
    try {
        println(named<Int>(null))
    } catch (e: IllegalStateException) {
        println(e.message)
    }
}
