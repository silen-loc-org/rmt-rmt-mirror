import java.util.Locale

fun locale(s: String): Locale =
    Locale.forLanguageTag(s).takeIf { it.language.isNotEmpty() } ?: throw IllegalArgumentException("bad")

fun plain(s: String): String = s.trim().takeIf { it.isNotEmpty() } ?: throw IllegalArgumentException("bad")

fun platformOrNull(s: String): Locale? = Locale.forLanguageTag(s).takeIf { it.language.isNotEmpty() }

val parse = { s: String -> Locale.forLanguageTag(s).takeIf { it.language.isNotEmpty() } ?: throw IllegalArgumentException("bad") }

fun direct(s: String): String = s.takeIf { it.length > 1 } ?: "short"

fun stored(s: String): Int {
    val t = s.trim().takeIf { it.isNotEmpty() }
    return t?.length ?: 0
}

fun main() {
    println(direct("abc"))
    println(stored(" a "))
    println(locale("en"))
    println(plain("a"))
    println(platformOrNull("en"))
    println(parse("en"))
}
