fun printable(debug: Boolean): String = if (debug) "d" else "p"

fun build(name: String, debug: Boolean): String =
    listOf("***** $name *****", printable(debug)).joinToString("\n")

fun mixed(name: String, sb: StringBuilder): List<CharSequence> = listOf(name, sb)

fun main() {
    println(build("a", true))
    println(mixed("x", StringBuilder("y")))
}
