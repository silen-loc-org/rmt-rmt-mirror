package p

import java.util.regex.Pattern

fun run(f: (String) -> String): String = f("a")
fun k(): String = run { n -> Pattern.quote(n) }
fun g(): (String) -> String = { n -> Pattern.quote(n) }
