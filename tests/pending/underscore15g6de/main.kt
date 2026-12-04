package p

fun a(xs: List<String>): String = listOf(1).fold(xs.last()) { acc, _ -> acc }
fun h(f: (Int) -> String): String = f(1).also { }
