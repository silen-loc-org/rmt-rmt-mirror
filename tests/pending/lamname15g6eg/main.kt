package p

fun k(xs: List<String>): List<String> = xs.map { it.trim() }

val f: (String) -> String = { it.uppercase() }

fun g(s: String): String = f(s)
