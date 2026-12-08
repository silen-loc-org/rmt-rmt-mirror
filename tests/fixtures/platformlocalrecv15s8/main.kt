import java.util.regex.Matcher
import java.util.regex.Pattern

private val pattern = Pattern.compile("(W/)?\"([^\"]+)\"")

fun parse(value: String): String? {
    val matcher = pattern.matcher(value)
    while (matcher.find()) {
        return matcher.tag() + matcher.isWeak()
    }
    return null
}

fun first(value: String): String {
    val matcher = pattern.matcher(value)
    matcher.find()
    return describe(matcher, matcher)
}

fun describe(a: Matcher, b: Matcher): String = "${a.groupCount()} ${b.groupCount()}"

private fun Matcher.isWeak(): Boolean = group(1) == "W/"

private fun Matcher.tag(): String = group(2)

class Parser {
    companion object {
        private val eTag = Pattern.compile("(W/)?\"([^\"]+)\"")

        fun parseTag(value: String): String? {
            val matcher = eTag.matcher(value)
            while (matcher.find()) {
                return matcher.tag() + matcher.isWeak()
            }
            return null
        }

        private fun Matcher.isWeak(): Boolean = group(1) == "W/"

        private fun Matcher.tag(): String = group(2)
    }
}

fun main() {
    println(Parser.parseTag("W/\"abc\""))
    println(parse("W/\"abc\""))
    println(parse("x"))
    println(first("\"q\""))
}
