fun a(text: String, loud: Boolean, n: Int): String =
    if (loud) text.uppercase().repeat(n) else text.lowercase()
fun main() { println(a("x", true, 1)) }
