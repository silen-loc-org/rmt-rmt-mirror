fun f(value: String): String? = value.let { it.takeIf(String::isNotEmpty) }

fun main() {
    println(f("a"))
}
