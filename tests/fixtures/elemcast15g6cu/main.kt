package p

fun f7(vararg a: (String) -> String) = a.fold("") { acc, g -> g(acc) }
fun f8(a: Array<String>) = a.fold("") { acc, s -> acc + s }
