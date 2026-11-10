fun pad(text: String, count: Int): String = text.repeat(count)

fun blank(text: String): Boolean = text.isBlank()

fun main() {
    println(pad("ab", 2))
    println("".isBlank())
    println("xyz".length)
    val n = "abc".length
    println(n + 1)
    println(blank(" "))
}
