fun c(s: String): String = s.replaceFirstChar(Char::uppercaseChar)

fun main() {
    println(c("abc"))
}
