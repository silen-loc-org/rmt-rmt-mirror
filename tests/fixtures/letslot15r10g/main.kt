fun f(name: String, currentValue: String?): String =
    currentValue?.let {
        val split = currentValue.split(",")
        (listOf(name) + split.map(String::trim)).joinToString(", ")
    } ?: name

fun main() {
    println(f("a", "b, c"))
}
