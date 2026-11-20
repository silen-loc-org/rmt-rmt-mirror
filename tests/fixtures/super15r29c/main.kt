open class Base(val transform: (String) -> String, val extra: Int = 1) {
    fun apply(s: String): String = transform(s) + extra
}

class Derived(text: String) : Base({ it.uppercase() }) {
    val label = text
}

fun main() {
    println(Derived("x").apply("abc"))
}
