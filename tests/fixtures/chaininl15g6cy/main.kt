package p

fun e(xs: List<String>) = xs.map { it.uppercase().trim() }
fun f(xs: List<String>) = xs.filter { it.trim().isEmpty() }
