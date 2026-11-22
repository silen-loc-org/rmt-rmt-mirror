fun f(s: String): String = s.ifEmpty { "x" }

fun main() {
    println(f(""))
}
