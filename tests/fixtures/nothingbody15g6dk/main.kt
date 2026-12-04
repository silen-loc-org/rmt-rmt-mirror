package p

fun e9(): Nothing = error("const")
fun e10(n: Int): Nothing = error(n)
fun e11(n: String): Nothing { error("a$n") }
fun e8(n: String): Nothing = error("missing '$n'")
