package p

fun f2(a: Array<String>) = a.first { it.length > 1 }
fun f3() = arrayOf("a").first { it.isEmpty() }
inline fun <reified T : Enum<T>> f5(s: String) = enumValues<T>().first { it.name == s }
