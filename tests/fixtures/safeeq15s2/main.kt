fun token(s: String): String? = if (s.isEmpty()) null else s

fun check(s: String, f: (String) -> Boolean): String =
    if (token(s)?.let(f) == true) "yes" else "no"

fun len(s: String?): Boolean = s?.length == 3

fun main() {
    println(check("a") { it == "a" })
    println(check("") { true })
    println(len("abc"))
}
