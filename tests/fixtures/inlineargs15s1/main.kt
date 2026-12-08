fun f(name: String, s: String): String =
    s.replaceFirst(
        Regex("""\{${Regex.escape(name)}}"""),
        "x"
    )

fun f2(name: String): Regex =
    Regex(
        "a" + name
    )

fun f3(name: String): Regex =
    Regex(
        """\{${Regex.escape(name)}}"""
    )

fun g(l: List<String>, name: String): String =
    l.find { it == name } ?: throw IllegalStateException()

fun g2(l: List<String>, name: String): String {
    val x = l.find { it == name } ?: "y"
    return x
}
