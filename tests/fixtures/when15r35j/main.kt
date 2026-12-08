fun keep(name: String, memo: String): String = when (name.lowercase()) {
    "content-length", "content-type", "content-encoding" -> memo
    else -> memo + name
}

fun main() {
    println(keep("Content-Type", "a"))
    println(keep("X-Other", "b"))
}
