fun sw(s: String): Int = when {
    s == "Aa" -> 1
    s == "BB" -> 2
    s == "x" || s == "yy" -> 3
    else -> 0
}
fun main() { println(sw("BB")); println(sw("yy")); println(sw("q")) }
