fun use(f: (String) -> Int): Int = f("42")

fun main() {
    println(use(String::toInt))
    val g: (String) -> Int = String::length
    println(g("abc"))
}
