data class Cookie(val name: String, val value: String)

fun String.unquoted(): String = removeSurrounding("\"")

fun toCookieList(s: String): List<Cookie> = s.split(";").map { it.trim() }.filter { it.isNotBlank() }.map { it.split("=", limit = 2).let { Cookie(it.elementAt(0), it.elementAtOrElse(1) { "\"\"" }.unquoted()) } }

fun main() {
    println(toCookieList("a=1; b=\"2\""))
}
