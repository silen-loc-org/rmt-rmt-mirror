fun g(a: List<String>): List<List<List<String>>> =
    a.map { part ->
        val subparts = part.split(";").map(String::trim)
        subparts.map { str -> str.split("=").map(String::trim) }
    }

fun main() {
    println(g(listOf("a;b=c")))
}
