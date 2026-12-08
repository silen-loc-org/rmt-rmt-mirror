fun StringBuilder.add(vararg parts: String): StringBuilder {
    for (part in parts) append(part)
    return this
}

fun join(a: String, b: String): String = StringBuilder()
    .add(a, ":")
    .add("//", b)
    .append(when {
        a.isBlank() -> b
        else -> "/$a"
    })
    .add("?", a)
    .toString()

fun main() {
    println(join("x", "y"))
}
