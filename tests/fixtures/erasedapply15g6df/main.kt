package p

class R(val s: String) { fun mark(x: Int): Int = x }

fun h(f: (Int) -> String): String = f(1).also { println(it) }
fun a(f: (Int) -> R, g: (R) -> Unit): R = f(1).apply { g(this) }
fun b(f: (Int) -> R): R = f(2).apply { mark(1) }
