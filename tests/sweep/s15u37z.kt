// An `@InlineOnly` receiver (`lowercase`) stored before a source inline call (`filter`): kotlinc writes the line
// again at the `nop` after the store, one line or two. Row 15u37z.
fun oneLine(): Int {
    val text = "Hello, World"
    return text.lowercase().filter { it.isLetter() }.length
}

fun twoLines(): Int {
    val text = "Hello, World"
    return text.lowercase()
        .filter { it.isLetter() }.length
}

fun split(): Int {
    val text = "Hello, World"
    val n = text.lowercase().filter { it.isLetter() }.length
    return n
}

fun main() {
    println(oneLine())
    println(twoLines())
    println(split())
}
