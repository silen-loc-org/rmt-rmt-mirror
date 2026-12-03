private val delimiters = Regex("[;]")

private fun String.safe() = replace(delimiters) { "%%%02X".format(it.value[0].code) }

fun first(text: String): Char = text[0]

fun main() {
    println("a;b".safe())
    println(first("xy"))
}
