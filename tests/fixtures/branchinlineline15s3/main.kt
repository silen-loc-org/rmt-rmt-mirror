fun String.pair(): Pair<String, String?> = split("=", limit = 2).let { l -> l.elementAt(0) to l.elementAtOrNull(1) }

fun String.pairs() = if (isNotEmpty()) split("&").map(String::pair) else listOf()

fun lens(xs: List<String>, c: Boolean): List<Int> = if (c) xs.map { it.length } else emptyList()

fun main() {
    println("a=1&b".pairs())
    println("".pairs())
    println(lens(listOf("ab"), true))
}
