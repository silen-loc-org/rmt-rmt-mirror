package p

fun foo(s: String) {}
fun <T> gen(t: T): T = t
fun e(): (String) -> Unit = { s -> gen(foo(s)) }
